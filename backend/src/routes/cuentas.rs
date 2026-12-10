//! Endpoints HTTP de cuentas abiertas y mesas (M23).

use super::*;
use crate::accounts;

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/v1/tables", get(list_tables).post(create_table))
        .route(
            "/v1/tables/{id}",
            axum::routing::patch(update_table).delete(delete_table),
        )
        .route(
            "/v1/salon/zones",
            get(list_zones).post(create_zone).delete(delete_zone),
        )
        .route("/v1/accounts", get(list_accounts).post(open_account))
        .route("/v1/accounts/{id}", get(get_account))
        .route("/v1/accounts/{id}/lines", post(add_line))
        .route(
            "/v1/accounts/{id}/lines/{line_id}",
            axum::routing::delete(remove_line),
        )
        .route("/v1/accounts/{id}/pay", post(pay_account))
        .route("/v1/accounts/{id}/report-unpaid", post(report_unpaid))
        .route("/v1/accounts/{id}/resolve", post(resolve_account))
        .route("/v1/accounts/{id}/cancel", post(cancel_account))
}

#[derive(Deserialize)]
struct TablesQuery {
    branch_id: Uuid,
}

async fn list_tables(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<TablesQuery>,
) -> ApiResult<Json<Vec<accounts::TableInfo>>> {
    let tables = accounts::list_tables(&state.pool, &user.claims, q.branch_id).await?;
    Ok(Json(tables))
}

async fn create_table(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<accounts::CreateTableRequest>,
) -> ApiResult<(StatusCode, Json<accounts::TableInfo>)> {
    let table = accounts::create_table(&state.pool, &user.claims, req).await?;
    Ok((StatusCode::CREATED, Json(table)))
}

async fn update_table(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<accounts::UpdateTableRequest>,
) -> ApiResult<Json<accounts::TableInfo>> {
    let table = accounts::update_table(&state.pool, &user.claims, id, req).await?;
    Ok(Json(table))
}

async fn delete_table(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    accounts::delete_table(&state.pool, &user.claims, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct DeleteZoneQuery {
    branch_id: Uuid,
    name: String,
}

async fn list_zones(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<TablesQuery>,
) -> ApiResult<Json<Vec<String>>> {
    let zones = accounts::list_zones(&state.pool, &user.claims, q.branch_id).await?;
    Ok(Json(zones))
}

async fn create_zone(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<accounts::CreateZoneRequest>,
) -> ApiResult<(StatusCode, Json<Vec<String>>)> {
    let zones = accounts::create_zone(&state.pool, &user.claims, req).await?;
    Ok((StatusCode::CREATED, Json(zones)))
}

async fn delete_zone(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<DeleteZoneQuery>,
) -> ApiResult<Json<Vec<String>>> {
    let zones = accounts::delete_zone(&state.pool, &user.claims, q.branch_id, &q.name).await?;
    Ok(Json(zones))
}

#[derive(Deserialize)]
struct AccountsQuery {
    branch_id: Uuid,
    #[serde(default)]
    status: Option<String>,
}

async fn list_accounts(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<AccountsQuery>,
) -> ApiResult<Json<Vec<accounts::AccountResponse>>> {
    let accs = accounts::list_accounts(&state.pool, &user.claims, q.branch_id, q.status).await?;
    Ok(Json(accs))
}

async fn get_account(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<accounts::AccountResponse>> {
    let acc = accounts::get_account(&state.pool, &user.claims, id).await?;
    Ok(Json(acc))
}

async fn open_account(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<accounts::OpenAccountRequest>,
) -> ApiResult<(StatusCode, Json<accounts::AccountResponse>)> {
    let acc = accounts::open_account(&state.pool, &user.claims, req).await?;
    Ok((StatusCode::OK, Json(acc)))
}

async fn add_line(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<accounts::AddLineRequest>,
) -> ApiResult<Json<accounts::AccountResponse>> {
    let acc = accounts::add_line(&state.pool, &user.claims, id, req).await?;
    Ok(Json(acc))
}

async fn remove_line(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, line_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<accounts::AccountResponse>> {
    let acc = accounts::remove_line(&state.pool, &user.claims, id, line_id).await?;
    Ok(Json(acc))
}

async fn pay_account(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<accounts::PayAccountRequest>,
) -> ApiResult<Json<crate::sales::SaleResponse>> {
    let sale = accounts::pay_account(&state.pool, &user.claims, id, req).await?;
    Ok(Json(sale))
}

async fn report_unpaid(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<accounts::ReportUnpaidRequest>,
) -> ApiResult<Json<accounts::AccountResponse>> {
    let acc = accounts::report_unpaid(&state.pool, &user.claims, id, req).await?;
    Ok(Json(acc))
}

async fn resolve_account(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<accounts::ResolveAccountRequest>,
) -> ApiResult<Json<accounts::AccountResponse>> {
    let acc = accounts::resolve_account(&state.pool, &user.claims, id, req).await?;
    Ok(Json(acc))
}

async fn cancel_account(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<accounts::AccountResponse>> {
    let acc = accounts::cancel_account(&state.pool, &user.claims, id).await?;
    Ok(Json(acc))
}
