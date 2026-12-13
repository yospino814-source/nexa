//! Adaptador OpenAI (`/v1/chat/completions`) con soporte de `tools` y `tool_calls`.

use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    ProviderEndpoint, ProviderError, ProviderKind, ProviderOutput, TokenUsage, ToolCall, ToolSpec,
    TurnMessage,
};

pub async fn complete_openai_compatible(
    http: &reqwest::Client,
    ep: &ProviderEndpoint,
    path: &str,
    kind: ProviderKind,
    system: &str,
    messages: &[TurnMessage],
    tools: &[ToolSpec],
) -> Result<ProviderOutput, ProviderError> {
    let url = format!("{}{}", ep.base_url, path);

    let mut wire_msgs = Vec::with_capacity(messages.len() + 1);
    wire_msgs.push(json!({ "role": "system", "content": system }));

    for m in messages {
        match m {
            TurnMessage::User(t) => {
                wire_msgs.push(json!({ "role": "user", "content": t }));
            }
            TurnMessage::AssistantText(t) => {
                wire_msgs.push(json!({ "role": "assistant", "content": t }));
            }
            TurnMessage::AssistantToolCalls { text, calls } => {
                let tc: Vec<Value> = calls
                    .iter()
                    .map(|c| {
                        json!({
                            "id": c.id,
                            "type": "function",
                            "function": {
                                "name": c.name,
                                "arguments": c.arguments.to_string(),
                            }
                        })
                    })
                    .collect();
                wire_msgs.push(json!({
                    "role": "assistant",
                    "content": text.clone().unwrap_or_default(),
                    "tool_calls": tc,
                }));
            }
            TurnMessage::ToolResults(results) => {
                for r in results {
                    wire_msgs.push(json!({
                        "role": "tool",
                        "tool_call_id": r.call_id,
                        "content": r.content,
                    }));
                }
            }
        }
    }

    let wire_tools: Vec<Value> = tools
        .iter()
        .map(|t| {
            json!({
                "type": "function",
                "function": {
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.parameters,
                }
            })
        })
        .collect();

    let mut body = json!({
        "model": ep.model,
        "messages": wire_msgs,
        "temperature": 0.2,
        "max_tokens": 1200,
    });
    if !wire_tools.is_empty() {
        body["tools"] = Value::Array(wire_tools);
        body["tool_choice"] = json!("auto");
    }

    let mut req = http
        .post(&url)
        .bearer_auth(&ep.api_key)
        .header("content-type", "application/json");
    if kind == ProviderKind::OpenRouter {
        req = req
            .header("HTTP-Referer", "https://nexapos.co")
            .header("X-Title", "NEXI Assistant");
    }
    let resp = req
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                ProviderError::Timeout
            } else {
                ProviderError::Network(e.to_string())
            }
        })?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        return Err(ProviderError::Http {
            status,
            body: text.chars().take(300).collect(),
        });
    }

    let data: Value = resp
        .json()
        .await
        .map_err(|e| ProviderError::Decode(e.to_string()))?;

    let msg = data
        .pointer("/choices/0/message")
        .cloned()
        .unwrap_or(Value::Null);

    let text = msg
        .get("content")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut tool_calls = Vec::new();
    if let Some(arr) = msg.get("tool_calls").and_then(Value::as_array) {
        for item in arr {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("call_{}", Uuid::new_v4().simple()));
            let Some(name) = item.pointer("/function/name").and_then(Value::as_str) else {
                continue;
            };
            let raw_args = item
                .pointer("/function/arguments")
                .and_then(Value::as_str)
                .unwrap_or("{}");
            let arguments = serde_json::from_str::<Value>(raw_args).unwrap_or_else(|_| json!({}));
            tool_calls.push(ToolCall {
                thought_signature: None,
                id,
                name: name.to_string(),
                arguments,
            });
        }
    }

    let prompt_tokens = data
        .pointer("/usage/prompt_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    let completion_tokens = data
        .pointer("/usage/completion_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    let total_tokens = data
        .pointer("/usage/total_tokens")
        .and_then(Value::as_u64)
        .map(|v| v as u32)
        .unwrap_or(prompt_tokens + completion_tokens);
    let cache_hit_tokens = data
        .pointer("/usage/prompt_cache_hit_tokens")
        .or_else(|| data.pointer("/usage/prompt_tokens_details/cached_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;

    Ok(ProviderOutput {
        text,
        tool_calls,
        usage: TokenUsage {
            prompt_tokens,
            completion_tokens,
            total_tokens,
            cache_hit_tokens,
        },
        provider: kind,
        model: ep.model.clone(),
    })
}

pub async fn complete(
    http: &reqwest::Client,
    ep: &ProviderEndpoint,
    system: &str,
    messages: &[TurnMessage],
    tools: &[ToolSpec],
) -> Result<ProviderOutput, ProviderError> {
    complete_openai_compatible(
        http,
        ep,
        "/v1/chat/completions",
        ProviderKind::OpenAi,
        system,
        messages,
        tools,
    )
    .await
}
