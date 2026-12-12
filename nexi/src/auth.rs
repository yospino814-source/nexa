use super::*;
use axum::{extract::Request, middleware::Next, response::Response};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

#[derive(Clone)]
pub struct Identity {
    pub project: Uuid,
    pub scope: Uuid,
    pub tenant: String,
    pub user: String,
    pub branch: Option<String>,
    pub permissions: Vec<String>,
    pub prompt: String,
    pub timezone: String,
    pub limit: i64,
}

pub async fn create(db: &PgPool, name: &str) -> anyhow::Result<()> {
    let id = Uuid::new_v4();
    let key = format!(
        "{id}.{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    );
    sqlx::query("insert into nexi_projects(id,name,api_key_hash) values($1,$2,$3)")
        .bind(id)
        .bind(name)
        .bind(Sha256::digest(key.as_bytes()).to_vec())
        .execute(db)
        .await?;
    println!("{key}");
    Ok(())
}

fn valid(key: &str, hash: &[u8]) -> bool {
    bool::from(Sha256::digest(key.as_bytes()).as_slice().ct_eq(hash))
}
pub async fn authenticate(
    State(app): State<App>,
    mut req: Request,
    next: Next,
) -> Result<Response, Error> {
    let headers = req.headers().clone();
    let header = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
    };
    let key = header("x-nexi-api-key").ok_or(StatusCode::UNAUTHORIZED)?;
    let project = key
        .split_once('.')
        .and_then(|(id, _)| id.parse::<Uuid>().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let (hash, prompt, timezone, limit): (Vec<u8>, String, String, i64) = sqlx::query_as(
        "select api_key_hash,system_prompt,timezone,daily_token_limit
             from nexi_projects
             where id=$1
             and active",
    )
    .bind(project)
    .fetch_optional(&app.db)
    .await?
    .ok_or(StatusCode::UNAUTHORIZED)?;
    if !valid(key, &hash) {
        return Err(StatusCode::UNAUTHORIZED.into());
    }
    let field = |name| {
        header(name)
            .filter(|s| s.len() <= 128)
            .map(str::to_owned)
            .ok_or(StatusCode::BAD_REQUEST)
    };
    let tenant = field("x-nexi-tenant-id")?;
    let user = field("x-nexi-user-id")?;
    let branch = header("x-nexi-branch-id").map(str::to_owned);
    let mut permissions: Vec<_> = header("x-nexi-permissions")
        .unwrap_or_default()
        .split(',')
        .map(|v| v.trim().to_owned())
        .collect();
    permissions.sort();
    permissions.dedup();
    let group = format!("{:x}", Sha256::digest(permissions.join(",")));
    let scope=sqlx::query_scalar(
"insert into nexi_scopes(project_id,external_tenant_id,external_user_id,branch,access_group)
             values($1,$2,$3,$4,$5)
             on conflict(project_id,external_tenant_id,external_user_id,branch,access_group)
             do update
             set branch=excluded.branch
             returning id",
)
 .bind(project)
.bind(&tenant)
.bind(&user)
.bind(branch.as_deref().unwrap_or_default())
.bind(group)
.fetch_one(&app.db).await?;
    req.extensions_mut().insert(Identity {
        project,
        scope,
        tenant,
        user,
        branch,
        permissions,
        prompt,
        timezone,
        limit,
    });
    Ok(next.run(req).await)
}

#[test]
fn rejects_wrong_secret() {
    let hash = Sha256::digest(b"original");
    assert!(valid("original", &hash));
    assert!(!valid("other", &hash));
}
