//! Numeración atómica unificada de documentos por sucursal (F0.6).
//!
//! Garantiza asignación secuencial sin huecos ni colisiones concurrentes
//! mediante `UPDATE ... RETURNING next_number`.

use chrono::NaiveDate;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::error::{ApiError, state};
use crate::tenancy::Scope;

type Tx<'a> = Transaction<'a, Postgres>;

/// Prefijo por defecto para cada tipo de documento soportado.
pub fn default_prefix_for(doc_type: &str) -> &'static str {
    match doc_type {
        "POS" | "VENTA" => "POS",
        "DEVOLUCION" => "DEV",
        "COMPRA" => "COM",
        "SEPARADO" => "SEP",
        "COTIZACION" => "COT",
        "ACUERDO_PAGO" => "ACP",
        "TRASLADO" => "TRA",
        "GASTO" => "GAS",
        "RUTA" => "RUT",
        _ => "DOC",
    }
}

/// Obtiene el siguiente consecutivo atómico para el tipo de documento en la sucursal.
///
/// Si no existe fila en `document_sequences`, la inicializa con el prefijo por defecto
/// y `next_number = 2`, retornando `(prefix, 1)`.
pub async fn next_tx(
    tx: &mut Tx<'_>,
    scope: &Scope,
    branch_id: Uuid,
    doc_type: &str,
) -> Result<(String, i64), ApiError> {
    // T-14: Los tipos fiscales DIAN nunca se auto-crean sin resolución autorizada.
    let requires_explicit_resolution = matches!(
        doc_type,
        "FEV_01" | "DEE_POS_20" | "CONTINGENCIA_03" | "CONTINGENCIA_04"
    );
    if !requires_explicit_resolution {
        let default_prefix = default_prefix_for(doc_type);
        // Asegurar que exista la fila de la secuencia interna
        sqlx::query(
            "insert into document_sequences (tenant_id, branch_id, doc_type, prefix, next_number)
             values ($1, $2, $3, $4, 1)
             on conflict (branch_id, doc_type) do nothing",
        )
        .bind(scope.tenant)
        .bind(branch_id)
        .bind(doc_type)
        .bind(default_prefix)
        .execute(&mut **tx)
        .await?;
    }

    // Bloquear fila y avanzar el contador (T-13: vigencia evaluada en zona horaria America/Bogota)
    let row: Option<(String, i64, Option<i64>, Option<i64>, bool, bool)> = sqlx::query_as(
        "update document_sequences
            set next_number = next_number + 1
          where branch_id = $1 and doc_type = $2
          returning prefix, next_number - 1, range_from, range_to,
                    coalesce(valid_from > (now() at time zone 'America/Bogota')::date, false),
                    coalesce(valid_until < (now() at time zone 'America/Bogota')::date, false)",
    )
    .bind(branch_id)
    .bind(doc_type)
    .fetch_optional(&mut **tx)
    .await?;

    let (prefix, number, range_from, range_to, not_yet_valid, expired) =
        row.ok_or_else(|| state(format!("sequence for {doc_type} not found")))?;

    if not_yet_valid {
        return Err(state("receipt numbering resolution is not yet valid"));
    }

    if expired {
        return Err(state("receipt numbering resolution has expired"));
    }

    if let Some(min) = range_from
        && number < min
    {
        return Err(state(format!(
            "numbering below authorized range for {doc_type} (min: {min})"
        )));
    }

    if let Some(limit) = range_to
        && number > limit
    {
        return Err(state(format!(
            "authorized numbering range exceeded for {doc_type} (limit: {limit})"
        )));
    }

    Ok((prefix, number))
}

/// Sincroniza la secuencia atómica de `document_sequences` al registrar una resolución DIAN activa.
/// Si cambia el prefijo, reinicia el contador en `range_from`; si el prefijo se mantiene,
/// nunca retrocede el consecutivo ya emitido (`greatest(next_number, range_from)`).
#[allow(clippy::too_many_arguments)]
pub async fn sync_from_resolution_tx(
    tx: &mut Tx<'_>,
    scope: &Scope,
    branch_id: Uuid,
    doc_type: &str,
    prefix: &str,
    resolution_number: &str,
    range_from: i64,
    range_to: i64,
    valid_from: NaiveDate,
    valid_until: NaiveDate,
) -> Result<(), ApiError> {
    sqlx::query(
        "insert into document_sequences
           (tenant_id, branch_id, doc_type, prefix, next_number,
            range_from, range_to, resolution_number, valid_from, valid_until)
         values ($1, $2, $3, $4, $5, $5, $6, $7, $8, $9)
         on conflict (branch_id, doc_type) do update
           set prefix = excluded.prefix,
               next_number = case
                 when document_sequences.prefix <> excluded.prefix then excluded.range_from
                 else greatest(document_sequences.next_number, excluded.range_from)
               end,
               range_from = excluded.range_from,
               range_to = excluded.range_to,
               resolution_number = excluded.resolution_number,
               valid_from = excluded.valid_from,
               valid_until = excluded.valid_until",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .bind(doc_type)
    .bind(prefix)
    .bind(range_from)
    .bind(range_to)
    .bind(resolution_number)
    .bind(valid_from)
    .bind(valid_until)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
