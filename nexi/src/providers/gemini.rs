//! Adaptador Google Gemini (`/v1beta/models/{model}:generateContent`) con
//! soporte nativo de `functionDeclarations`, `functionCall` y `functionResponse`.

use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    ProviderEndpoint, ProviderError, ProviderKind, ProviderOutput, TokenUsage, ToolCall, ToolSpec,
    TurnMessage,
};

fn clean_schema_for_gemini(schema: &Value) -> Value {
    // Gemini API rechaza `additionalProperties` en functionDeclarations.
    match schema {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if k == "additionalProperties" {
                    continue;
                }
                out.insert(k.clone(), clean_schema_for_gemini(v));
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(clean_schema_for_gemini).collect()),
        other => other.clone(),
    }
}

pub async fn complete(
    http: &reqwest::Client,
    ep: &ProviderEndpoint,
    system: &str,
    messages: &[TurnMessage],
    tools: &[ToolSpec],
) -> Result<ProviderOutput, ProviderError> {
    let url = format!("{}/v1beta/models/{}:generateContent", ep.base_url, ep.model);

    let mut contents = Vec::with_capacity(messages.len());
    for m in messages {
        match m {
            TurnMessage::User(t) => {
                contents.push(json!({
                    "role": "user",
                    "parts": [{ "text": t }]
                }));
            }
            TurnMessage::AssistantText(t) => {
                contents.push(json!({
                    "role": "model",
                    "parts": [{ "text": t }]
                }));
            }
            TurnMessage::AssistantToolCalls { text, calls } => {
                let mut parts = Vec::new();
                if let Some(t) = text
                    && !t.trim().is_empty()
                {
                    parts.push(json!({ "text": t }));
                }
                for c in calls {
                    let mut part = json!({"functionCall": {"name": c.name, "args": c.arguments}});
                    if let Some(signature) = &c.thought_signature {
                        part["thoughtSignature"] = json!(signature);
                    }
                    parts.push(part);
                }
                contents.push(json!({ "role": "model", "parts": parts }));
            }
            TurnMessage::ToolResults(results) => {
                let parts: Vec<Value> = results
                    .iter()
                    .map(|r| {
                        let parsed = serde_json::from_str::<Value>(&r.content)
                            .unwrap_or_else(|_| json!({ "result": r.content }));
                        let response_obj = if parsed.is_object() {
                            parsed
                        } else {
                            json!({ "data": parsed })
                        };
                        json!({
                            "functionResponse": {
                                "name": r.name,
                                "response": response_obj
                            }
                        })
                    })
                    .collect();
                contents.push(json!({ "role": "user", "parts": parts }));
            }
        }
    }

    let fn_decls: Vec<Value> = tools
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "parameters": clean_schema_for_gemini(&t.parameters),
            })
        })
        .collect();

    let mut body = json!({
        "systemInstruction": {
            "parts": [{ "text": system }]
        },
        "contents": contents,
        "generationConfig": {
            "temperature": 0.2,
            "maxOutputTokens": 1200
        }
    });
    if !fn_decls.is_empty() {
        body["tools"] = json!([{ "functionDeclarations": fn_decls }]);
    }

    let resp = http
        .post(&url)
        .header("x-goog-api-key", &ep.api_key)
        .header("content-type", "application/json")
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

    let parts = data
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut texts = Vec::new();
    let mut tool_calls = Vec::new();
    for p in parts {
        if let Some(t) = p.get("text").and_then(Value::as_str)
            && !t.trim().is_empty()
        {
            texts.push(t.trim().to_string());
        }
        if let Some(fc) = p.get("functionCall")
            && let Some(name) = fc.get("name").and_then(Value::as_str)
        {
            let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
            tool_calls.push(ToolCall {
                id: format!("gem_{}", Uuid::new_v4().simple()),
                name: name.to_string(),
                arguments: args,
                thought_signature: p
                    .get("thoughtSignature")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            });
        }
    }

    let prompt_tokens = data
        .pointer("/usageMetadata/promptTokenCount")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    let completion_tokens = data
        .pointer("/usageMetadata/candidatesTokenCount")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    let total_tokens = data
        .pointer("/usageMetadata/totalTokenCount")
        .and_then(Value::as_u64)
        .map(|v| v as u32)
        .unwrap_or(prompt_tokens + completion_tokens);
    let cache_hit_tokens = data
        .pointer("/usageMetadata/cachedContentTokenCount")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;

    Ok(ProviderOutput {
        text: if texts.is_empty() {
            None
        } else {
            Some(texts.join("\n"))
        },
        tool_calls,
        usage: TokenUsage {
            prompt_tokens,
            completion_tokens,
            total_tokens,
            cache_hit_tokens,
        },
        provider: ProviderKind::Gemini,
        model: ep.model.clone(),
    })
}
