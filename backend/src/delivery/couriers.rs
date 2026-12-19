use super::*;

pub(super) fn identity(
    kind: Option<&str>,
    number: Option<&str>,
    fleet: Option<&str>,
    phone: Option<&str>,
) -> ApiResult<(Option<Vec<u8>>, Option<String>)> {
    if let Some(f) = fleet {
        if !matches!(f, "OWN" | "EXTERNAL")
            || !phone.is_some_and(|s| {
                s.len() == 13 && s.starts_with("+573") && s[1..].bytes().all(|b| b.is_ascii_digit())
            })
        {
            return Err(validation(
                "Revisa el tipo de domiciliario y el WhatsApp colombiano",
            ));
        }
    }
    if kind.is_none() && number.is_none() {
        return Ok((None, None));
    }
    let value = number.unwrap_or("").trim().to_ascii_uppercase();
    if !matches!(kind, Some("CC" | "CE" | "PPT" | "PAS"))
        || !(4..=20).contains(&value.len())
        || !value
            .bytes()
            .all(|c| c.is_ascii_digit() || (kind != Some("CC") && c.is_ascii_alphabetic()))
    {
        return Err(validation("Revisa el tipo y número de documento"));
    }
    let key = std::env::var("COURIER_DOCUMENT_KEY").unwrap_or_default();
    if key.trim().len() < 32 {
        return Err(state(
            "Configura COURIER_DOCUMENT_KEY en el servidor antes de guardar documentos",
        ));
    }
    let (encrypted, mut nonce) =
        crate::fiscal::signer::encrypt_vault_secret(key.as_bytes(), value.as_bytes())
            .map_err(|_| state("No se pudo proteger el documento"))?;
    nonce.extend(encrypted);
    let last = &value[value.len() - 4..];
    Ok((
        Some(nonce),
        last.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| last.to_owned()),
    ))
}

pub(super) fn validate_rules(input: &serde_json::Value) -> ApiResult<()> {
    let rules = input
        .as_object()
        .ok_or_else(|| validation("Reglas inválidas"))?;
    for (key, rule) in rules {
        if !matches!(key.as_str(), "OWN" | "EXTERNAL") && key.parse::<Uuid>().is_err() {
            return Err(validation("Domiciliario inválido"));
        }
        for (field, max) in [("fixed", 999999999_i64), ("percent", 100)] {
            let value = rule[field].as_str().and_then(|v| v.parse::<Decimal>().ok());
            if !value
                .is_some_and(|v| v >= Decimal::ZERO && v <= Decimal::from(max) && v.scale() <= 2)
            {
                return Err(validation(
                    "Revisa el pago fijo y el porcentaje entre 0 y 100",
                ));
            }
        }
    }
    Ok(())
}

pub(super) async fn invite(
    State(app): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<BranchQuery>,
) -> ApiResult<Json<Uuid>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:manage")?;
    scope.require_permission("users:manage")?;
    let code = Uuid::new_v4();
    let result=sqlx::query("update public.delivery_couriers set invite_digest=sha256(uuid_send($1)),invite_branch=$2,invite_until=now()+interval '24 hours'
        where id=$3 and tenant_id=$4 and user_id is null and active and phone is not null and (cardinality(allowed_branch_ids)=0 or $2=any(allowed_branch_ids))")
        .bind(code).bind(req.branch_id).bind(id).bind(scope.tenant).execute(&mut *tx).await?;
    if result.rows_affected() != 1 {
        return Err(state("Revisa la sede, el número y si ya tiene acceso"));
    }
    tx.commit().await?;
    Ok(Json(code))
}

pub(super) async fn accept(
    State(app): State<AppState>,
    user: AuthUser,
    Json(code): Json<Uuid>,
) -> ApiResult<Json<Uuid>> {
    let mut tx = crate::db::begin_scope_tx(&app.pool, &user.claims, None, None).await?;
    let branch: Option<Uuid> = sqlx::query_scalar("select public.accept_courier_link($1)")
        .bind(code)
        .fetch_one(&mut *tx)
        .await?;
    let branch = branch
        .ok_or_else(|| validation("Enlace vencido, utilizado o cuenta ya vinculada a esta sede"))?;
    tx.commit().await?;
    Ok(Json(branch))
}

#[test]
fn validates_pay_and_identity() {
    use serde_json::json;
    assert!(validate_rules(&json!({"OWN":{"fixed":"0","percent":"70"}})).is_ok());
    assert!(validate_rules(&json!({"EXTERNAL":{"fixed":"0","percent":"101"}})).is_err());
    assert!(validate_rules(&json!({"OWN":{"fixed":"-1","percent":"0"}})).is_err());
    assert!(identity(Some("CC"), Some("abcd"), None, None).is_err());
    assert!(identity(None, None, Some("OWN"), Some("300")).is_err());
}
