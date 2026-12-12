use super::*;
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use providers::{ProviderEndpoint, ProviderKind, TurnMessage, router::*};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

async fn call(
    app: &Router,
    key: &str,
    tenant: &str,
    user: &str,
    path: &str,
    data: Option<Value>,
) -> (u16, Value) {
    let req = Request::builder()
        .uri(path)
        .method(if data.is_some() { "POST" } else { "GET" })
        .header("X-Nexi-Api-Key", key)
        .header("X-Nexi-Tenant-Id", tenant)
        .header("X-Nexi-User-Id", user)
        .header("content-type", "application/json")
        .body(Body::from(data.map(|v| v.to_string()).unwrap_or_default()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status().as_u16();
    let bytes = to_bytes(res.into_body(), 100000).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn invalid_key_is_401() {
    let db = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://localhost/unused")
        .unwrap();
    let app = router(App::new(db).unwrap());
    assert_eq!(
        call(&app, "invalid", "t", "u", "/v1/usage", None).await.0,
        401
    );
}

async fn fake_provider() -> (NexiConfig, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let fake=Router::new().route("/v1/chat/completions",post(||async{Json(json!({"choices":[{"message":{"content":"respuesta"}}],"usage":{"prompt_tokens":4,"completion_tokens":3,"total_tokens":7}}))})).fallback(||async{StatusCode::TOO_MANY_REQUESTS});
    let task = tokio::spawn(async move { axum::serve(listener, fake).await.unwrap() });
    let ep = ProviderEndpoint {
        base_url,
        model: "test".into(),
        api_key: "fake".into(),
    };
    let cfg = NexiConfig {
        enabled: true,
        timeout: Duration::from_secs(3),
        max_tool_rounds: 2,
        routing_mode: "free".into(),
        default_provider: ProviderKind::Gemini,
        gemini: Some(ep.clone()),
        groq: Some(ep),
        openrouter: None,
        openai: None,
        deepseek: None,
        anthropic: None,
    };
    (cfg, task)
}

#[tokio::test]
async fn gemini_429_falls_back_to_groq() {
    let (cfg, task) = fake_provider().await;
    assert_eq!(
        candidate_order(&cfg, QueryComplexity::Simple),
        [ProviderKind::Gemini, ProviderKind::Groq]
    );
    let out = complete_with_fallback(
        &reqwest::Client::new(),
        &cfg,
        QueryComplexity::Simple,
        None,
        "",
        &[TurnMessage::User("hola".into())],
        &[],
    )
    .await
    .unwrap();
    assert_eq!(out.provider, ProviderKind::Groq);
    assert_eq!(out.usage.total_tokens, 7);
    task.abort();
}

async fn project(db: &PgPool) -> String {
    let id = Uuid::new_v4();
    let key = format!("{id}.{}", Uuid::new_v4());
    sqlx::query("insert into nexi_projects(id,name,api_key_hash) values($1,'test',$2)")
        .bind(id)
        .bind(Sha256::digest(&key).to_vec())
        .execute(db)
        .await
        .unwrap();
    key
}

#[tokio::test]
async fn postgres_scope_graph_history_and_usage() {
    let Ok(url) = std::env::var("NEXI_TEST_URL") else {
        eprintln!("Set NEXI_TEST_URL to exercise SQL");
        return;
    };
    let db = PgPool::connect(&url).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    let key = project(&db).await;
    let other = project(&db).await;
    let (cfg, task) = fake_provider().await;
    let app = router(App {
        db,
        cfg,
        http: reqwest::Client::new(),
    });
    let graph = "/v1/graph";
    assert_eq!(
        call(&app, &format!("{key}x"), "t", "u", graph, None)
            .await
            .0,
        401
    );
    let data = json!({"nodes":["Café"],"edges":[]});
    assert_eq!(
        call(&app, &key, "t", "u", graph, Some(data.clone()))
            .await
            .0,
        200
    );
    assert_eq!(
        call(&app, &key, "t", "u", "/v1/graph/refresh", Some(json!({})))
            .await
            .1,
        data
    );
    let (status, c) = call(&app, &key, "t", "u", "/v1/conversations", Some(json!({}))).await;
    assert_eq!(status, 201);
    let path = format!("/v1/conversations/{}", c["id"].as_str().unwrap());
    let messages = format!("{path}/messages");
    let send = Some(json!({"content":"hola","idempotency_key":"1"}));
    let pair = call(&app, &key, "t", "u", &messages, send.clone()).await;
    assert_eq!(pair.1["assistant_message"]["content"], "respuesta");
    assert_eq!(
        call(&app, &key, "t", "u", &messages, send.clone()).await,
        pair
    );
    assert_eq!(
        call(&app, &key, "t", "u", "/v1/usage", None).await.1["tokens_today"],
        7
    );
    for (k, t, u) in [
        (&other, "t", "u"),
        (&key, "other", "u"),
        (&key, "t", "other"),
    ] {
        assert_eq!(call(&app, k, t, u, graph, None).await.1, json!({}));
        assert_eq!(call(&app, k, t, u, &messages, None).await.0, 404);
        assert_eq!(call(&app, k, t, u, &messages, send.clone()).await.0, 404);
        assert_eq!(
            call(&app, k, t, u, "/v1/usage", None).await.1["tokens_today"],
            0
        );
        assert_eq!(
            call(&app, k, t, u, &format!("{path}/archive"), Some(json!({})))
                .await
                .0,
            404
        );
    }
    assert_eq!(
        call(
            &app,
            &key,
            "t",
            "u",
            &format!("{path}/archive"),
            Some(json!({}))
        )
        .await
        .1["status"],
        "ARCHIVED"
    );
    assert_eq!(call(&app, &key, "t", "u", &messages, send).await.0, 404);
    task.abort();
}
