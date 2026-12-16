//! Server-to-server adapter. No browser headers are passed through.
use super::{api::check_chat_rate, graph, tools::registry};
use crate::{
    AppState,
    auth::{AuthUser, Claims},
    error::{self, ApiError},
    tenancy::{self, Scope},
};
use axum::{
    Extension, Json, Router,
    extract::{Query, Request, State},
    http::{HeaderMap, Method, StatusCode},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use subtle::ConstantTimeEq;
use uuid::Uuid;

// Leave time for the API to serialize a 504 before the global 15 s limit.
const CHAT_WINDOW: Duration = Duration::from_secs(13);
const RESPONSE_MARGIN: Duration = Duration::from_secs(1);

fn model_budget(remaining: Duration) -> Result<u64, ApiError> {
    let ms = remaining.saturating_sub(RESPONSE_MARGIN).as_millis() as u64;
    if ms == 0 {
        return Err(timeout());
    }
    Ok(ms)
}

#[derive(Clone)]
pub(super) struct Remote {
    base: String,
    key: String,
    http: reqwest::Client,
}
fn setting(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|s| !s.is_empty())
}

impl Remote {
    pub(super) fn configured() -> Option<Self> {
        let base = setting("NEXI_API_URL")?;
        let key = setting("NEXI_API_KEY")?;
        Some(Self {
            base: base.trim_end_matches('/').to_string(),
            key,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(13))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("HTTP client"),
        })
    }
    pub(super) fn routes(self) -> Router<AppState> {
        Router::new()
            .route("/v1/assistant/chat", post(forward))
            .route("/v1/assistant/conversations", get(forward).post(forward))
            .route("/v1/assistant/conversations/{id}", get(forward))
            .route(
                "/v1/assistant/conversations/{id}/messages",
                get(forward).post(forward),
            )
            .route("/v1/assistant/conversations/{id}/archive", post(forward))
            .route("/v1/assistant/usage", get(forward))
            .route("/v1/assistant/graph", get(forward))
            .route("/v1/assistant/graph/refresh", post(forward))
            .layer(Extension(self))
    }

    pub(super) async fn usage(
        &self,
        state: &AppState,
        claims: &Claims,
        branch: Option<Uuid>,
    ) -> Result<super::usage::NexiUsageStats, ApiError> {
        let scope = authorize(state, claims, branch, "nexi:use").await?;
        let (_, Json(value)) = self
            .request(&scope, Method::GET, "/usage", &Value::Null)
            .await?;
        serde_json::from_value(value).map_err(|_| offline())
    }

    async fn request(
        &self,
        scope: &Scope,
        method: Method,
        path: &str,
        data: &Value,
    ) -> Result<(StatusCode, Json<Value>), ApiError> {
        self.request_until(scope, method, path, data, None).await
    }

    async fn request_until(
        &self,
        scope: &Scope,
        method: Method,
        path: &str,
        data: &Value,
        deadline: Option<tokio::time::Instant>,
    ) -> Result<(StatusCode, Json<Value>), ApiError> {
        let mut permissions: Vec<_> = registry::all_tools()
            .iter()
            .map(|t| t.required_permission)
            .chain(["costs:read", "margins:read", "nexi:history"])
            .filter(|p| p.split('|').any(|code| scope.has_permission(code)))
            .collect();
        permissions.sort_unstable();
        permissions.dedup();
        let mut req = self
            .http
            .request(method.clone(), format!("{}/v1{path}", self.base))
            .header("X-Nexi-Api-Key", &self.key)
            .header("X-Nexi-Tenant-Id", scope.tenant.to_string())
            .header("X-Nexi-User-Id", scope.user.to_string())
            .header("X-Nexi-Permissions", permissions.join(","));
        if let Some(branch) = scope.branch {
            req = req.header("X-Nexi-Branch-Id", branch.to_string());
        }
        if method == Method::POST {
            req = req.json(data);
        }
        if let Some(end) = deadline {
            let remaining = end.saturating_duration_since(tokio::time::Instant::now());
            req = req
                .timeout(remaining)
                .header("x-nexi-budget-ms", model_budget(remaining)?.to_string());
        }
        let res = req
            .send()
            .await
            .map_err(|e| if e.is_timeout() { timeout() } else { offline() })?;
        let status = res.status();
        if status == StatusCode::GATEWAY_TIMEOUT {
            return Err(timeout());
        }
        if status == StatusCode::SERVICE_UNAVAILABLE {
            return Err(error::coded(
                status,
                "NEXI_PROVIDER_UNAVAILABLE",
                "NEXI no pudo consultar los proveedores de análisis. Inténtelo de nuevo en un momento.",
                None,
            ));
        }
        if status.is_server_error() || status == StatusCode::UNAUTHORIZED {
            return Err(offline());
        }
        Ok((status, Json(res.json().await.map_err(|_| offline())?)))
    }
}

fn timeout() -> ApiError {
    error::coded(
        StatusCode::GATEWAY_TIMEOUT,
        "NEXI_PROVIDER_TIMEOUT",
        "NEXI tardó demasiado en consultar los proveedores. Inténtelo con una pregunta más puntual.",
        None,
    )
}
fn offline() -> ApiError {
    error::coded(
        StatusCode::BAD_GATEWAY,
        "NEXI_UNAVAILABLE",
        "No se pudo consultar NEXI. Intente de nuevo.",
        None,
    )
}
#[derive(Deserialize)]
struct Params {
    branch_id: Option<Uuid>,
}

async fn authorize(
    state: &AppState,
    claims: &Claims,
    branch: Option<Uuid>,
    permission: &str,
) -> Result<Scope, ApiError> {
    let (scope, tx) = if let Some(id) = branch {
        tenancy::begin_in_branch(&state.pool, claims, id).await?
    } else {
        tenancy::begin(&state.pool, claims).await?
    };
    scope.require_permission(permission)?;
    tx.commit().await?;
    Ok(scope)
}
async fn forward(
    State(state): State<AppState>,
    user: AuthUser,
    Extension(remote): Extension<Remote>,
    Query(q): Query<Params>,
    req: Request,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let path = req.uri().path();
    let chat = req.method() == Method::POST
        && (path == "/v1/assistant/chat" || path.ends_with("/messages"));
    let deadline = tokio::time::Instant::now() + CHAT_WINDOW;
    let work = forward_inner(state, user, remote, q, req, chat.then_some(deadline));
    if chat {
        tokio::time::timeout_at(deadline, work)
            .await
            .map_err(|_| timeout())?
    } else {
        work.await
    }
}

async fn forward_inner(
    state: AppState,
    user: AuthUser,
    remote: Remote,
    q: Params,
    req: Request,
    deadline: Option<tokio::time::Instant>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let method = req.method().clone();
    let path = req
        .uri()
        .path()
        .trim_start_matches("/v1/assistant")
        .to_owned();
    // Reject malformed IDs before URL parsing or normalization by reqwest.
    if let Some(rest) = path.strip_prefix("/conversations/") {
        rest.split('/')
            .next()
            .and_then(|s| s.parse::<Uuid>().ok())
            .ok_or_else(|| error::validation("Identificador inválido"))?;
    }
    let target = req
        .uri()
        .query()
        .map_or_else(|| path.clone(), |s| format!("{path}?{s}"));
    let bytes = axum::body::to_bytes(req.into_body(), 128 * 1024)
        .await
        .map_err(|_| error::validation("Solicitud demasiado grande"))?;
    let data: Value = if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes).map_err(|_| error::validation("JSON inválido"))?
    };
    let params: Params =
        serde_json::from_value(data.clone()).map_err(|_| error::validation("Sede inválida"))?;
    let branch = params.branch_id.or(q.branch_id);
    let history =
        path.starts_with("/conversations") && (method == Method::GET || path.ends_with("/archive"));
    let permission = if history { "nexi:history" } else { "nexi:use" };
    let scope = authorize(&state, &user.claims, branch, permission).await?;
    let chat = deadline.is_some();
    if chat {
        check_chat_rate(scope.tenant, scope.user)?;
    }
    if path.starts_with("/graph") || chat {
        let snapshot = graph::get_or_refresh_graph(
            &state.pool,
            &user.claims,
            scope.branch,
            path.ends_with("/refresh"),
        )
        .await?;
        let value = serde_json::to_value(snapshot).map_err(|_| offline())?;
        let synced = remote
            .request(
                &scope,
                Method::POST,
                if path.ends_with("/refresh") {
                    "/graph/refresh"
                } else {
                    "/graph"
                },
                &value,
            )
            .await?;
        if !chat || !synced.0.is_success() {
            return Ok(synced);
        }
    }
    let response = remote
        .request_until(&scope, method.clone(), &target, &data, deadline)
        .await?;
    // The legacy history and archive calls omit branch_id. Probe only branches
    // for which membership and history permission are revalidated.
    if history
        && branch.is_none()
        && path.starts_with("/conversations/")
        && response.0 == StatusCode::NOT_FOUND
    {
        for b in tenancy::branches(&state.pool, &user.claims).await? {
            if Some(b.id) == scope.branch {
                continue;
            }
            if let Ok(other) = authorize(&state, &user.claims, Some(b.id), permission).await
                && other.tenant == scope.tenant
            {
                let result = remote
                    .request(&other, method.clone(), &target, &data)
                    .await?;
                if result.0 != StatusCode::NOT_FOUND {
                    return Ok(result);
                }
            }
        }
    }
    Ok(response)
}

// Graph snapshots are pushed by the POS adapter. Exclude the local graph
// refresh tool because it can write a cache entry.
fn exposed(name: &str) -> bool {
    name != "explorar_grafo_negocio"
}
pub fn catalog() -> Value {
    Value::Array(registry::all_tools().into_iter().filter(|t|exposed(t.name)).map(|t|json!({
 "tool_name":t.name,"description":t.description,"parameters_schema":t.parameters,"required_permission":t.required_permission
 })).collect())
}
#[derive(Deserialize)]
struct Call {
    tenant: Uuid,
    user: Uuid,
    branch: Option<Uuid>,
    tool: String,
    input: Value,
    timestamp: i64,
}
fn verify(headers: &HeaderMap, secret: &str) -> Option<Call> {
    let supplied = headers.get("x-nexi-connector-secret")?.as_bytes();
    if secret.len() < 32 || !bool::from(Sha256::digest(secret).ct_eq(&Sha256::digest(supplied))) {
        return None;
    }
    let data = headers.get("x-nexi-payload")?.as_bytes();
    let signature = URL_SAFE_NO_PAD
        .decode(headers.get("x-nexi-signature")?.as_bytes())
        .ok()?;
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(data);
    mac.verify_slice(&signature).ok()?;
    let call: Call = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(data).ok()?).ok()?;
    (call.timestamp.abs_diff(chrono::Utc::now().timestamp()) <= 60).then_some(call)
}

pub(super) async fn connector(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let call = setting("NEXI_CONNECTOR_SECRET")
        .and_then(|s| verify(&headers, &s))
        .ok_or_else(|| {
            error::coded(
                StatusCode::UNAUTHORIZED,
                "NEXI_SIGNATURE",
                "Firma inválida.",
                None,
            )
        })?;
    execute(&state, call).await
}
async fn execute(state: &AppState, call: Call) -> Result<Json<Value>, ApiError> {
    let claims = Claims {
        sub: call.user,
        app_metadata: json!({"tenant_id":call.tenant,"branch_id":call.branch}),
    };
    let scope = authorize(state, &claims, call.branch, "nexi:use").await?;
    if scope.tenant != call.tenant
        || scope.branch != call.branch
        || !exposed(&call.tool)
        || !call.input.is_object()
    {
        return Err(error::validation("Consulta inválida"));
    }
    let result = registry::execute_tool(
        &state.pool,
        &claims,
        scope.branch,
        scope.role == "DUENO",
        &scope.permissions,
        &call.tool,
        &call.input,
    )
    .await;
    if result.status != "OK" {
        return Err(error::coded(
            StatusCode::FORBIDDEN,
            "NEXI_TOOL_DENIED",
            "Consulta no disponible.",
            None,
        ));
    }
    Ok(Json(
        serde_json::from_str(&result.output_json).map_err(|_| offline())?,
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn graph_and_model_share_the_chat_window() {
        let window = super::CHAT_WINDOW;
        assert!(window < crate::REQUEST_TIMEOUT);
        assert_eq!(super::model_budget(window).unwrap(), 12_000);
        assert_eq!(
            super::model_budget(window - std::time::Duration::from_secs(4)).unwrap(),
            8_000
        );
        assert!(super::model_budget(super::RESPONSE_MARGIN).is_err());
    }

    use super::*;
    use crate::{auth::JwtValidator, authn::AuthnConfig, test_support::*};
    use tower::ServiceExt;

    #[test]
    fn signed_requests_reject_tampering_and_replay_after_expiry() {
        let secret = Uuid::new_v4().simple().to_string();
        let mut headers = HeaderMap::new();
        headers.insert("x-nexi-connector-secret", secret.parse().unwrap());
        for seconds in [0, 120] {
            let payload=URL_SAFE_NO_PAD.encode(json!({"tenant":Uuid::new_v4(),"user":Uuid::new_v4(),"branch":null,"tool":"ventas_por_producto","input":{},"timestamp":chrono::Utc::now().timestamp()-seconds}).to_string());
            let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
            mac.update(payload.as_bytes());
            headers.insert(
                "x-nexi-signature",
                URL_SAFE_NO_PAD
                    .encode(mac.finalize().into_bytes())
                    .parse()
                    .unwrap(),
            );
            headers.insert("x-nexi-payload", payload.parse().unwrap());
            assert_eq!(verify(&headers, &secret).is_some(), seconds == 0);
            headers.insert("x-nexi-payload", "tampered".parse().unwrap());
            assert!(verify(&headers, &secret).is_none());
        }
    }

    #[tokio::test]
    async fn proxy_derives_identity_and_connector_obeys_rls() {
        let (Some(admin), Some(pool)) = (admin_pool().await, app_pool().await) else {
            return;
        };
        let tenant = seed_tenant(&admin).await;
        let branch = seed_branch(&admin, tenant).await;
        let user = seed_user(&admin).await;
        seed_membership(&admin, tenant, Some(branch), user, "SUPERVISOR").await;
        let jwt = JwtValidator::for_tests();
        let token = jwt.issue(user).unwrap();
        let state = AppState {
            pool,
            jwt,
            authn: std::sync::Arc::new(AuthnConfig::for_tests()),
        };
        let call = |branch| Call {
            tenant,
            user,
            branch: Some(branch),
            tool: "valoracion_inventario".into(),
            input: json!({}),
            timestamp: 0,
        };
        let Json(value) = execute(&state, call(branch)).await.unwrap();
        assert!(value["total_valor"].is_null());
        assert!(execute(&state, call(Uuid::new_v4())).await.is_err());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let mock = Router::new().route(
            "/v1/conversations",
            post(move |headers: HeaderMap| async move {
                assert_eq!(headers["x-nexi-user-id"], user.to_string());
                assert_eq!(headers["x-nexi-tenant-id"], tenant.to_string());
                assert_eq!(headers["x-nexi-branch-id"], branch.to_string());
                assert!(
                    !headers["x-nexi-permissions"]
                        .to_str()
                        .unwrap()
                        .contains("costs:read")
                );
                assert!(!headers.contains_key("authorization"));
                (StatusCode::CREATED, Json(json!({"id":Uuid::new_v4()})))
            }),
        );
        let server = tokio::spawn(async move { axum::serve(listener, mock).await.unwrap() });
        let app = Remote {
            base,
            key: "test".into(),
            http: reqwest::Client::new(),
        }
        .routes()
        .with_state(state);
        let req = axum::http::Request::post("/v1/assistant/conversations")
            .header("authorization", format!("Bearer {token}"))
            .header("x-nexi-user-id", "forged")
            .body(axum::body::Body::from(
                json!({"branch_id":branch}).to_string(),
            ))
            .unwrap();
        assert_eq!(
            app.oneshot(req).await.unwrap().status(),
            StatusCode::CREATED
        );
        server.abort();
    }
}
