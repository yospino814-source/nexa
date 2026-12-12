use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use providers::{ToolCall, ToolSpec};
use sha2::Sha256;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Deserialize, sqlx::FromRow)]
pub struct Tool {
    tool_name: String,
    description: String,
    parameters_schema: Value,
    required_permission: String,
    #[serde(skip)]
    http_endpoint: String,
}
impl Tool {
    pub fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: self.tool_name.clone(),
            description: self.description.clone(),
            parameters: self.parameters_schema.clone(),
        }
    }
}

pub async fn register(db: &PgPool, id: Uuid, endpoint: &str) -> anyhow::Result<()> {
    let url = reqwest::Url::parse(endpoint)?;
    anyhow::ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.query().is_none()
            && url.fragment().is_none(),
        "Invalid endpoint"
    );
    let tools: Vec<Tool> = serde_json::from_reader(std::io::stdin())?;
    let mut tx = db.begin().await?;
    for t in tools {
        anyhow::ensure!(
            !t.required_permission.is_empty() && t.parameters_schema["type"] == "object",
            "Invalid tool"
        );
        sqlx::query(
"insert into nexi_tools(project_id,tool_name,description,parameters_schema,http_endpoint,required_permission)
             values($1,$2,$3,$4,$5,$6)
             on conflict(project_id,tool_name) do update
             set description=excluded.description,
             parameters_schema=excluded.parameters_schema,http_endpoint=excluded.http_endpoint,required_permission=excluded.required_permission",
)
 .bind(id)
.bind(t.tool_name)
.bind(t.description)
.bind(t.parameters_schema)
.bind(endpoint)
.bind(t.required_permission)
.execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}
pub async fn allowed(a: &App, i: &Identity) -> Result<Vec<Tool>, Error> {
    Ok(sqlx::query_as(
        "select *
             from nexi_tools
             where project_id=$1
             and required_permission=any($2)
             order by tool_name",
    )
    .bind(i.project)
    .bind(&i.permissions)
    .fetch_all(&a.db)
    .await?)
}
async fn request(a: &App, i: &Identity, tools: &[Tool], call: &ToolCall) -> anyhow::Result<String> {
    let t = tools
        .iter()
        .find(|t| t.tool_name == call.name)
        .ok_or_else(|| anyhow::anyhow!("unknown tool"))?;
    let secret = std::env::var(format!("NEXI_CONNECTOR_SECRET_{}", i.project.simple()))?;
    anyhow::ensure!(
        secret.len() >= 32 && call.arguments.is_object(),
        "invalid configuration"
    );
    let payload=URL_SAFE_NO_PAD.encode(json!({"tenant":i.tenant,"user":i.user,"branch":i.branch,"tool":call.name,"input":call.arguments,
 "timestamp":SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs()}).to_string());
    anyhow::ensure!(payload.len() < 6000, "payload too large");
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())?;
    mac.update(payload.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    let mut reply = a
        .http
        .get(&t.http_endpoint)
        .timeout(Duration::from_secs(4))
        .header("X-Nexi-Connector-Secret", secret)
        .header("X-Nexi-Signature", signature)
        .header("X-Nexi-Payload", payload)
        .send()
        .await?
        .error_for_status()?;
    let mut data = Vec::new();
    while let Some(chunk) = reply.chunk().await? {
        anyhow::ensure!(data.len() + chunk.len() <= 64000, "result too large");
        data.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice::<Value>(&data)?.to_string())
}
pub async fn execute(
    a: &App,
    i: &Identity,
    tools: &[Tool],
    call: &ToolCall,
    turn: Uuid,
) -> Result<String, Error> {
    let started = Instant::now();
    let result = request(a, i, tools, call).await;
    sqlx::query(
        "insert into nexi_tool_runs(scope_id,turn_id,tool_name,success,latency_ms)
             values($1,$2,$3,$4,$5)",
    )
    .bind(i.scope)
    .bind(turn)
    .bind(&call.name)
    .bind(result.is_ok())
    .bind(started.elapsed().as_millis() as i64)
    .execute(&a.db)
    .await?;
    Ok(result.unwrap_or_else(|_| json!({"error":"Consulta no disponible"}).to_string()))
}
