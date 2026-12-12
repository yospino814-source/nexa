use super::*;
#[derive(Deserialize, Default)]
pub struct Options {
    channel: Option<String>,
    title: Option<String>,
    limit: Option<i64>,
}
pub async fn create(
    State(a): State<App>,
    Extension(i): Extension<Identity>,
    Json(o): Json<Options>,
) -> Result<(StatusCode, Json<Value>), Error> {
    let title: String = o
        .title
        .as_deref()
        .unwrap_or("Nueva consulta")
        .trim()
        .chars()
        .take(70)
        .collect();
    let row = sqlx::query_scalar(
        "insert into nexi_conversations as c(scope_id,branch_id,channel,title)
             values($1,$2,$3,$4)
             returning to_jsonb(c)-'scope_id'-'memory'",
    )
    .bind(i.scope)
    .bind(i.branch)
    .bind(o.channel.as_deref().unwrap_or("POS"))
    .bind(title)
    .fetch_one(&a.db)
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}
pub async fn list(
    State(a): State<App>,
    Extension(i): Extension<Identity>,
    Query(o): Query<Options>,
) -> Reply {
    let rows = sqlx::query_scalar(
        "select to_jsonb(c)-'scope_id'-'memory'
             from nexi_conversations c
             where scope_id=$1
             and status='ACTIVE'
             and ($2::text is null or channel=$2)
             order by last_message_at desc limit 100",
    )
    .bind(i.scope)
    .bind(o.channel)
    .fetch_all(&a.db)
    .await?;
    Ok(Json(Value::Array(rows)))
}
pub async fn one(
    State(a): State<App>,
    Extension(i): Extension<Identity>,
    Path(id): Path<Uuid>,
) -> Reply {
    Ok(Json(
        sqlx::query_scalar(
            "select to_jsonb(c)-'scope_id'-'memory'
             from nexi_conversations c
             where scope_id=$1
             and id=$2",
        )
        .bind(i.scope)
        .bind(id)
        .fetch_one(&a.db)
        .await?,
    ))
}
pub async fn archive(
    State(a): State<App>,
    Extension(i): Extension<Identity>,
    Path(id): Path<Uuid>,
) -> Reply {
    Ok(Json(
        sqlx::query_scalar(
            "update nexi_conversations c
             set status='ARCHIVED',updated_at=now()
             where scope_id=$1
             and id=$2
             returning to_jsonb(c)-'scope_id'-'memory'",
        )
        .bind(i.scope)
        .bind(id)
        .fetch_one(&a.db)
        .await?,
    ))
}
pub async fn messages(
    State(a): State<App>,
    Extension(i): Extension<Identity>,
    Path(id): Path<Uuid>,
    Query(o): Query<Options>,
) -> Reply {
    let _ = one(State(a.clone()), Extension(i.clone()), Path(id)).await?;
    let mut rows = sqlx::query_scalar(
        "select to_jsonb(m)-'turn_id'-'idempotency_key'
             from nexi_messages m
             join nexi_conversations c on c.id=m.conversation_id
             where c.scope_id=$1
             and c.id=$2
             order by m.created_at desc limit $3",
    )
    .bind(i.scope)
    .bind(id)
    .bind(o.limit.unwrap_or(100).clamp(1, 200))
    .fetch_all(&a.db)
    .await?;
    rows.reverse();
    Ok(Json(Value::Array(rows)))
}
// Rank catalog records before truncating a large snapshot.
pub fn context(snapshot: &Value, question: &str) -> String {
    let text = snapshot.to_string();
    if text.len() <= 12000 {
        return text;
    }
    let query = question.to_lowercase();
    let words: Vec<_> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 4)
        .take(20)
        .collect();
    let mut candidates = Vec::new();
    if let Some(fields) = snapshot.as_object() {
        for (key, value) in fields {
            for item in value
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(std::slice::from_ref(value))
            {
                let line = format!("{key}: {item}");
                let lower = line.to_lowercase();
                let hits = words.iter().filter(|word| lower.contains(**word)).count();
                candidates.push((std::cmp::Reverse(hits), line));
            }
        }
    }
    candidates.sort_by_key(|(rank, _)| *rank);
    let mut result = String::new();
    for (_, line) in candidates {
        if result.len() + line.len() > 12000 {
            continue;
        }
        result.push_str(&line);
        result.push('\n');
    }
    if result.is_empty() {
        text.chars().take(12000).collect()
    } else {
        result
    }
}
#[test]
fn retrieves_late_catalog_items() {
    let mut nodes = vec!["sin coincidencias"; 1200];
    nodes.push("panela orgánica");
    assert!(context(&json!({"nodes":nodes}), "¿Tiene panela?").contains("panela orgánica"));
}
pub async fn graph(State(a): State<App>, Extension(i): Extension<Identity>) -> Reply {
    Ok(Json(
        sqlx::query_scalar("select snapshot from nexi_graphs where scope_id=$1")
            .bind(i.scope)
            .fetch_optional(&a.db)
            .await?
            .unwrap_or(json!({})),
    ))
}
pub async fn replace(
    State(a): State<App>,
    Extension(i): Extension<Identity>,
    Json(data): Json<Value>,
) -> Reply {
    if !data.is_object() || data.to_string().len() > 512000 {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    sqlx::query(
        "insert into nexi_graphs(scope_id,snapshot)
             values($1,$2)
             on conflict(scope_id) do update
             set snapshot=excluded.snapshot,refreshed_at=now()",
    )
    .bind(i.scope)
    .bind(&data)
    .execute(&a.db)
    .await?;
    Ok(Json(data))
}
pub async fn refresh(a: State<App>, i: Extension<Identity>, Json(data): Json<Value>) -> Reply {
    if data == json!({}) {
        sqlx::query("update nexi_graphs set refreshed_at=now() where scope_id=$1")
            .bind(i.scope)
            .execute(&a.db)
            .await?;
        graph(a, i).await
    } else {
        replace(a, i, Json(data)).await
    }
}
pub async fn usage(State(a): State<App>, Extension(i): Extension<Identity>) -> Reply {
    Ok(Json(sqlx::query_scalar(
"with day as (select date_trunc('day',now(),$2) as start),
             visible as (select id
             from nexi_scopes
             where project_id=$1
             and external_tenant_id=$4
             and external_user_id=$5),
             calls as (select *
             from nexi_usage,day
             where scope_id in (select id
             from visible)
             and created_at>=start),
             runs as (select *
             from nexi_tool_runs,day
             where scope_id in (select id
             from visible)
             and created_at>=start)
             select jsonb_build_object('messages_today',count(distinct turn_id),'tokens_today',coalesce(sum(tokens),0),
             'daily_token_limit',$3::bigint,'avg_latency_ms',coalesce(avg(latency_ms),0)::bigint,
             'tool_runs_today',(select count(*)
             from runs),'tool_errors_today',(select count(*)
             from runs
             where not success))
             from calls",
)
 .bind(i.project)
.bind(i.timezone)
.bind(i.limit)
.bind(i.tenant)
.bind(i.user)
.fetch_one(&a.db).await?))
}
