//! Endpoints HTTP de PIN del dueño y autorizaciones de descuentos (M22).

use super::*;
use crate::pin;

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/v1/me/pin", put(set_my_pin))
        .route("/v1/pin-authorizations", get(list_pin_authorizations))
}

async fn set_my_pin(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<pin::SetPinRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    pin::set_owner_pin(&state.pool, &user.claims, req).await?;
    Ok(Json(json!({ "status": "ok" })))
}

async fn list_pin_authorizations(
    State(state): State<AppState>,
    user: AuthUser,
    Query(filter): Query<pin::PinAuthorizationFilter>,
) -> ApiResult<Json<Vec<pin::PinAuthorizationDto>>> {
    let items = pin::list_pin_authorizations(&state.pool, &user.claims, filter).await?;
    Ok(Json(items))
}
