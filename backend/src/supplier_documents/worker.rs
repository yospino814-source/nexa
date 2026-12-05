//! Lectura en segundo plano de fotos y PDF, como `fiscal::spawn_worker`.
//!
//! Cada 2 s aparta los documentos en PROCESANDO (`FOR UPDATE SKIP LOCKED`
//! dentro de `private.supplier_documents_claim`), llama a Claude fuera de la
//! transacción, cruza los productos y deja el documento POR_REVISAR o
//! FALLIDO. Sin `ANTHROPIC_API_KEY` no arranca.

use std::time::Duration;

use sqlx::PgPool;
use uuid::Uuid;

use super::extract::{self, AiConfig};
use super::service;
use crate::db;

/// Documentos por ciclo.
const BATCH: i32 = 3;

pub fn spawn_worker(pool: PgPool) {
    let Some(cfg) = AiConfig::from_env() else {
        tracing::info!("sin ANTHROPIC_API_KEY: la lectura de facturas con IA está apagada");
        return;
    };
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        loop {
            tick.tick().await;
            if let Err(e) = process_due(&pool, &cfg, BATCH).await {
                tracing::error!(error = %e, "falló el ciclo de lectura de facturas");
            }
        }
    });
}

/// Aparta y lee lo pendiente. Devuelve cuántos documentos tomó.
pub async fn process_due(pool: &PgPool, cfg: &AiConfig, limit: i32) -> anyhow::Result<usize> {
    let due: Vec<(Uuid, Uuid, Uuid)> =
        sqlx::query_as("select id, tenant_id, branch_id from private.supplier_documents_claim($1)")
            .bind(limit)
            .fetch_all(pool)
            .await?;
    for (id, tenant, branch) in &due {
        if let Err(e) = process_one(pool, cfg, *id, *tenant, *branch).await {
            tracing::error!(%id, error = %e, "falló la lectura de una factura");
            // Que no quede colgado: se marca FALLIDO para reintentar.
            if let Ok(mut tx) = db::begin_system_tx(pool, *tenant, Some(*branch)).await
                && service::mark_failed(&mut tx, *id, extract::MSG_FAILED)
                    .await
                    .is_ok()
            {
                let _ = tx.commit().await;
            }
        }
    }
    Ok(due.len())
}

async fn process_one(
    pool: &PgPool,
    cfg: &AiConfig,
    id: Uuid,
    tenant: Uuid,
    branch: Uuid,
) -> anyhow::Result<()> {
    // 1. Archivos y pistas, en una transacción corta.
    let mut tx = db::begin_system_tx(pool, tenant, Some(branch)).await?;
    let files = service::files_for_reading(&mut tx, id).await?;
    let known = service::known_codes(&mut tx, id).await?;
    tx.commit().await?;

    // 2. Claude, fuera de la transacción.
    let result = if files.is_empty() {
        Err(extract::MSG_FAILED.to_string())
    } else {
        extract::extract(cfg, &files, &known).await
    };

    // 3. Resultado, solo si nadie lo descartó o reintentó mientras tanto.
    let mut tx = db::begin_system_tx(pool, tenant, Some(branch)).await?;
    let still: Option<bool> = sqlx::query_scalar(
        "select d.status_id = public.tipo_id('DOC_PROVEEDOR', 'PROCESANDO') and d.claimed_at is not null
           from supplier_documents d where d.id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if still != Some(true) {
        return Ok(());
    }
    match result {
        Ok(ex) => {
            service::apply_extraction(
                &mut tx,
                tenant,
                id,
                ex.invoice,
                Some(&ex.model),
                Some(&ex.raw),
            )
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        }
        Err(msg) => service::mark_failed(&mut tx, id, &msg).await?,
    }
    tx.commit().await?;
    Ok(())
}
