//! NEXI Assistant 1.0 — asistente de IA nativo de NEXA POS (solo lectura).
//!
//! Estructura modular:
//! - [`api`]: endpoints HTTP (`/v1/assistant/*`), canales y digest para n8n
//! - [`orchestrator`]: ciclo de razonamiento con herramientas y límites
//! - [`conversation`]: persistencia de conversaciones y mensajes en PostgreSQL (RLS)
//! - [`memory`]: resúmenes automáticos de conversaciones largas
//! - [`prompts`]: instrucciones, especialistas y defensa contra prompt injection
//! - [`context`]: resolución de identidad, negocio, sede y hora de Colombia
//! - [`graph`]: grafo estructural por negocio/sede en PostgreSQL (`nexi_business_graphs`)
//! - [`guardrails`]: detección de prompt injection y redacción de PII en logs
//! - [`usage`]: monitoreo de tokens, caché, latencia, `nexi_tool_runs` y tope diario
//! - [`providers`]: adaptadores intercambiables (Gemini, Groq, OpenRouter, DeepSeek, OpenAI) y router
//! - [`tools`]: registro cerrado de 11 herramientas de solo lectura

pub mod api;
pub mod context;
pub mod conversation;
pub mod graph;
pub mod guardrails;
pub mod memory;
pub mod orchestrator;
pub mod prompts;
pub mod providers;
pub mod remote;
pub mod tools;
pub mod usage;

#[cfg(test)]
mod db_tests;

pub use api::{handle_whatsapp_inbound, router};
