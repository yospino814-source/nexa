//! Captura de facturas de proveedor (entrega 1).
//!
//! El cajero sube fotos, un PDF, el XML de la DIAN o el ZIP del proveedor.
//! El XML se lee en el momento ([`xml_dian`]); las fotos y el PDF los lee
//! Claude en segundo plano ([`worker`], [`extract`]). Cada línea se cruza con
//! el catálogo ([`matching`]) y el servidor revisa cuadres, NIT y fecha
//! ([`validate`]). Al confirmar se crea, aprueba y recibe la compra en una
//! sola transacción y se guarda la memoria del proveedor ([`service`]).
//!
//! Contrato: `docs/diseno/captura-facturas-contrato.md`.

pub mod extract;
pub mod matching;
pub mod parsed;
pub mod service;
pub mod validate;
pub mod worker;
pub mod xml_dian;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::AppState;
use crate::auth::AuthUser;
use crate::error::ApiError;
use crate::routes::{Body, Path, Query};

pub use matching::ProductSuggestion;
pub use validate::CostAlert;

/// Límite del cuerpo del POST: 20 MB de archivos en base64 (+33 %) y margen.
pub const UPLOAD_BODY_LIMIT: usize = 28 * 1024 * 1024;

// ------------------------------------------------------------------ tipos

#[derive(Debug, Clone, Serialize)]
pub struct SupplierDocumentSummary {
    pub id: Uuid,
    pub status: String,
    pub source: String,
    pub supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    pub invoice_number: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub total: Option<Decimal>,
    pub line_count: i64,
    pub purchase_id: Option<Uuid>,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub duplicate_of: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SupplierDocumentLine {
    pub id: Uuid,
    pub line_no: i32,
    pub raw_code: Option<String>,
    pub raw_barcode: Option<String>,
    pub raw_description: String,
    pub qty: Decimal,
    pub unit_raw: Option<String>,
    pub pack_factor: Decimal,
    pub units_total: Decimal,
    pub unit_cost: Option<Decimal>,
    pub discount: Option<Decimal>,
    pub tax_rate: Option<Decimal>,
    /// ICL de la línea (licores); null sin `costs:read`.
    pub icl_amount: Option<Decimal>,
    pub line_total: Option<Decimal>,
    pub product_id: Option<Uuid>,
    pub product_name: Option<String>,
    pub match_method: Option<String>,
    pub match_score: Option<Decimal>,
    pub suggestions: Vec<ProductSuggestion>,
    pub low_confidence: Vec<String>,
    pub cost_alert: Option<CostAlert>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SupplierDocumentChecks {
    pub lines_sum: Option<Decimal>,
    pub totals_match: Option<bool>,
    pub nit_valid: Option<bool>,
    pub date_ok: Option<bool>,
    pub duplicate_purchase_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SupplierDocumentDetail {
    #[serde(flatten)]
    pub summary: SupplierDocumentSummary,
    pub branch_id: Uuid,
    pub cufe: Option<String>,
    pub supplier_nit: Option<String>,
    pub supplier_name_raw: Option<String>,
    pub subtotal: Option<Decimal>,
    pub tax_total: Option<Decimal>,
    pub pages: i64,
    pub warnings: Vec<String>,
    pub checks: SupplierDocumentChecks,
    pub lines: Vec<SupplierDocumentLine>,
    pub can_see_costs: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UploadFile {
    #[serde(default)]
    pub name: String,
    pub mime: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UploadRequest {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub files: Vec<UploadFile>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ListQuery {
    pub branch_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewSupplier {
    pub name: String,
    #[serde(default)]
    pub nit: Option<String>,
    pub person_type: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ConfirmSupplier {
    Existing { supplier_id: Uuid },
    New { new: NewSupplier },
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewProduct {
    pub name: String,
    #[serde(default)]
    pub barcode: Option<String>,
    #[serde(default)]
    pub sale_price: Option<Decimal>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConfirmLine {
    #[serde(default)]
    pub line_id: Option<Uuid>,
    #[serde(default)]
    pub product_id: Option<Uuid>,
    #[serde(default)]
    pub new_product: Option<NewProduct>,
    pub qty: Decimal,
    pub pack_factor: Decimal,
    #[serde(default)]
    pub unit_cost: Option<Decimal>,
    #[serde(default)]
    pub lot_code: Option<String>,
    #[serde(default)]
    pub expires_at: Option<NaiveDate>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConfirmRequest {
    pub id: Uuid,
    pub supplier: ConfirmSupplier,
    #[serde(default)]
    pub location_id: Option<Uuid>,
    pub lines: Vec<ConfirmLine>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConfirmResponse {
    pub purchase_id: Uuid,
    pub products_count: i64,
    pub units_received: Decimal,
    pub document: SupplierDocumentDetail,
}

#[derive(Debug, Serialize)]
pub struct ListResponse {
    pub items: Vec<SupplierDocumentSummary>,
}

// ------------------------------------------------------------------ rutas

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/v1/purchases/documents",
            get(list_documents)
                .post(upload_document)
                .layer(DefaultBodyLimit::max(UPLOAD_BODY_LIMIT)),
        )
        .route("/v1/purchases/documents/{id}", get(get_document))
        .route(
            "/v1/purchases/documents/{id}/files/{page}",
            get(get_document_file),
        )
        .route(
            "/v1/purchases/documents/{id}/confirm",
            post(confirm_document),
        )
        .route("/v1/purchases/documents/{id}/retry", post(retry_document))
        .route(
            "/v1/purchases/documents/{id}/discard",
            post(discard_document),
        )
}

type ApiResult<T> = Result<T, ApiError>;

async fn upload_document(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<UploadRequest>,
) -> ApiResult<(StatusCode, Json<SupplierDocumentSummary>)> {
    let summary = service::upload(&state.pool, &user.claims, req).await?;
    Ok((StatusCode::ACCEPTED, Json(summary)))
}

async fn list_documents(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<ListQuery>,
) -> ApiResult<Json<ListResponse>> {
    let items = service::list(&state.pool, &user.claims, q).await?;
    Ok(Json(ListResponse { items }))
}

async fn get_document(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<SupplierDocumentDetail>> {
    Ok(Json(service::get(&state.pool, &user.claims, id).await?))
}

async fn get_document_file(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, page)): Path<(Uuid, i32)>,
) -> ApiResult<Response> {
    let (mime, data) = service::file(&state.pool, &user.claims, id, page).await?;
    let mut res = data.into_response();
    let h = res.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&mime) {
        h.insert(header::CONTENT_TYPE, v);
    }
    h.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("inline"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(res)
}

async fn confirm_document(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<ConfirmRequest>,
) -> ApiResult<Json<ConfirmResponse>> {
    Ok(Json(
        service::confirm(&state.pool, &user.claims, id, req).await?,
    ))
}

async fn retry_document(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<SupplierDocumentDetail>> {
    Ok(Json(service::retry(&state.pool, &user.claims, id).await?))
}

async fn discard_document(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<SupplierDocumentDetail>> {
    Ok(Json(service::discard(&state.pool, &user.claims, id).await?))
}
