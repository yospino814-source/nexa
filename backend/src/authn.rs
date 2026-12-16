//! Cuentas propias de Nexa: registro, login, sesión con refresh token rotativo,
//! verificación de correo y restablecimiento de clave.
//!
//! - Claves con Argon2 (en un hilo aparte: es costoso a propósito).
//! - Acceso: JWT de 15 minutos (ver `auth.rs`). Sesión: refresh token opaco en
//!   cookie `HttpOnly`, rotativo y con detección de reuso.
//! - La BD solo se toca con funciones `private.auth_*` (security definer).

use std::net::SocketAddr;
use std::sync::OnceLock;

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use axum::extract::{ConnectInfo, State};
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{AppendHeaders, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::AppState;
use crate::auth::{ACCESS_TTL_SECONDS, AuthUser, JwtValidator};
use crate::error::{self, ApiError, coded};
use crate::routes::Body;

/// Cookie de la sesión (refresh token). Solo la ve el servidor.
const REFRESH_COOKIE: &str = "nexa_rt";
/// Marca que el navegador sí tiene sesión; la lee `proxy.ts` para decidir si
/// manda a /login. No contiene secretos.
const MARKER_COOKIE: &str = "nexa_sid";

/// Sesión con "Recordarme": 30 días. Sin marcar: 12 horas y se cierra con el navegador.
const REMEMBER_TTL_SECONDS: i32 = 30 * 24 * 3600;
const SESSION_TTL_SECONDS: i32 = 12 * 3600;
const VERIFY_TTL_MINUTES: i32 = 24 * 60;
const RESET_TTL_MINUTES: i32 = 60;

const MIN_PASSWORD: usize = 8;
/// Tope para que una clave enorme no sirva de ataque al costo de Argon2.
const MAX_PASSWORD: usize = 128;

/// Configuración de la autenticación, leída del entorno al arrancar.
#[derive(Clone)]
pub struct AuthnConfig {
    /// Dirección pública de la app (para los enlaces de los correos).
    pub app_url: String,
    resend_api_key: Option<String>,
    mail_from: String,
    turnstile_secret: Option<String>,
    /// Solo desarrollo: confirma el correo al registrarse (sin enviar nada).
    pub auto_verify_email: bool,
    // Permite entrar sin acreditar la propiedad del correo.
    password_only: bool,
    /// Solo desarrollo: escribe los enlaces en el log si no hay servicio de correo.
    log_links: bool,
    cookie_secure: bool,
    cookie_path: String,
    http: reqwest::Client,
}

fn env_flag(name: &str) -> bool {
    matches!(std::env::var(name).as_deref(), Ok("1" | "true"))
}

fn env_opt(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

impl AuthnConfig {
    fn verification_required(&self) -> bool {
        !self.password_only && !self.auto_verify_email
    }

    pub fn from_env() -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(8))
            .build()
            .expect("build http client");
        let cfg = Self {
            app_url: env_opt("APP_URL")
                .unwrap_or_else(|| "http://localhost:3000".into())
                .trim_end_matches('/')
                .to_string(),
            resend_api_key: env_opt("RESEND_API_KEY"),
            mail_from: env_opt("MAIL_FROM").unwrap_or_else(|| "Nexa POS <no-responder@localhost>".into()),
            turnstile_secret: env_opt("TURNSTILE_SECRET_KEY"),
            auto_verify_email: env_flag("AUTH_AUTO_VERIFY_EMAIL"),
            password_only: env_flag("AUTH_PASSWORD_ONLY"),
            log_links: env_flag("AUTH_LOG_LINKS"),
            // Seguro por defecto: solo se apaga en desarrollo sin HTTPS.
            cookie_secure: std::env::var("AUTH_COOKIE_SECURE").map_or(true, |v| v != "0"),
            cookie_path: env_opt("AUTH_COOKIE_PATH").unwrap_or_else(|| "/api/v1/auth".into()),
            http,
        };
        if cfg.resend_api_key.is_none() && !cfg.auto_verify_email {
            tracing::warn!(
                "RESEND_API_KEY vacío: los correos de verificación y de restablecer clave no se envían"
            );
        }
        if cfg.auto_verify_email {
            tracing::warn!("AUTH_AUTO_VERIFY_EMAIL activo: los correos se confirman solos (solo desarrollo)");
        }
        cfg
    }

    /// Configuración para pruebas: sin correo, sin captcha y con cookies sin Secure.
    #[cfg(test)]
    pub fn for_tests() -> Self {
        Self {
            app_url: "http://localhost:3000".into(),
            resend_api_key: None,
            mail_from: "Nexa <test@localhost>".into(),
            turnstile_secret: None,
            auto_verify_email: false,
            password_only: false,
            log_links: false,
            cookie_secure: false,
            cookie_path: "/api/v1/auth".into(),
            http: reqwest::Client::new(),
        }
    }

    /// Valida el token anti-bots de Turnstile. Sin clave secreta configurada no se pide.
    async fn verify_captcha(&self, token: Option<&str>, ip: Option<&str>) -> Result<(), ApiError> {
        let Some(secret) = &self.turnstile_secret else {
            return Ok(());
        };
        let token = token.map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| {
            coded(
                StatusCode::UNPROCESSABLE_ENTITY,
                "CAPTCHA_REQUIRED",
                "Confirmá que no sos un robot e intentá de nuevo.",
                None,
            )
        })?;
        let mut body = json!({ "secret": secret, "response": token });
        if let Some(ip) = ip {
            body["remoteip"] = json!(ip);
        }
        let ok = match self
            .http
            .post("https://challenges.cloudflare.com/turnstile/v0/siteverify")
            .json(&body)
            .send()
            .await
        {
            Ok(res) => res
                .json::<serde_json::Value>()
                .await
                .map(|v| v["success"].as_bool().unwrap_or(false))
                .unwrap_or(false),
            Err(err) => {
                tracing::warn!(%err, "Turnstile no respondió");
                false
            }
        };
        if ok {
            Ok(())
        } else {
            Err(coded(
                StatusCode::UNPROCESSABLE_ENTITY,
                "CAPTCHA_FAILED",
                "No pudimos verificar que no seas un robot. Intentá de nuevo.",
                None,
            ))
        }
    }

    /// Envía un correo por Resend. Un fallo se registra pero no rompe la petición
    /// (siempre se responde igual para no revelar qué correos existen).
    async fn send_mail(&self, to: &str, subject: &str, html: String, link: &str) {
        let Some(key) = &self.resend_api_key else {
            if self.log_links {
                tracing::info!(%to, %link, "correo no enviado (sin RESEND_API_KEY); enlace de desarrollo");
            }
            return;
        };
        let result = self
            .http
            .post("https://api.resend.com/emails")
            .bearer_auth(key)
            .json(&json!({ "from": self.mail_from, "to": [to], "subject": subject, "html": html }))
            .send()
            .await;
        match result {
            Ok(res) if res.status().is_success() => {}
            Ok(res) => tracing::error!(status = %res.status(), "Resend rechazó el correo"),
            Err(err) => tracing::error!(%err, "no se pudo enviar el correo"),
        }
    }

    async fn send_verification(&self, to: &str, name: &str, token: &str) {
        let link = format!("{}/login?verificar={token}", self.app_url);
        let html = mail_html(
            &format!("Hola {}, confirmá tu correo", escape_html(name)),
            "Para activar tu cuenta de Nexa POS, tocá el botón. El enlace sirve por 24 horas.",
            "Confirmar mi correo",
            &link,
        );
        self.send_mail(to, "Confirmá tu correo en Nexa POS", html, &link).await;
    }

    async fn send_reset(&self, to: &str, name: &str, token: &str) {
        let link = format!("{}/login/restablecer?token={token}", self.app_url);
        let html = mail_html(
            &format!("Hola {}, creá una contraseña nueva", escape_html(name)),
            "Pediste restablecer tu contraseña. Tocá el botón para crear una nueva. El enlace sirve por 1 hora. Si no fuiste vos, ignorá este correo.",
            "Crear contraseña nueva",
            &link,
        );
        self.send_mail(to, "Restablecé tu contraseña de Nexa POS", html, &link).await;
    }
}

fn escape_html(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&#39;".to_string(),
            c => c.to_string(),
        })
        .collect()
}

fn mail_html(title: &str, text: &str, button: &str, link: &str) -> String {
    format!(
        "<div style=\"font-family:Arial,sans-serif;max-width:480px;margin:auto;color:#171a25\">\
         <h2>{title}</h2><p>{text}</p>\
         <p><a href=\"{link}\" style=\"display:inline-block;background:#3d4fe0;color:#fff;\
         padding:12px 20px;border-radius:10px;text-decoration:none;font-weight:600\">{button}</a></p>\
         <p style=\"font-size:12px;color:#5b6170\">Si el botón no abre, copiá este enlace en el navegador:<br>{link}</p></div>"
    )
}

// ------------------------------------------------------------------ utilidades

/// Token aleatorio de 256 bits (dos UUID v4) en base64 URL-safe.
fn random_token() -> String {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Lo que se guarda de un token: su hash sha256 en hexadecimal.
fn token_hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn hash_blocking(password: &str) -> Result<String, ApiError> {
    let mut salt_bytes = [0u8; 32];
    salt_bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    salt_bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    let salt = SaltString::encode_b64(&salt_bytes)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("salt error: {e}")))?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("hash error: {e}")))
}

/// Hash de relleno para gastar el mismo tiempo cuando el correo no existe.
fn dummy_hash() -> &'static str {
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY.get_or_init(|| hash_blocking("relleno-para-igualar-tiempos").unwrap_or_default())
}

async fn hash_password(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || hash_blocking(&password))
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("join error: {e}")))?
}

async fn verify_password(password: String, hash: String) -> bool {
    tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash)
            .map(|parsed| {
                Argon2::default()
                    .verify_password(password.as_bytes(), &parsed)
                    .is_ok()
            })
            .unwrap_or(false)
    })
    .await
    .unwrap_or(false)
}

fn valid_email(email: &str) -> bool {
    let e = email.trim();
    e.len() <= 254
        && !e.contains(char::is_whitespace)
        && e.split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.'))
}

fn check_password(password: &str) -> Result<(), ApiError> {
    let len = password.chars().count();
    if len < MIN_PASSWORD {
        return Err(error::validation(format!(
            "La contraseña debe tener al menos {MIN_PASSWORD} caracteres"
        )));
    }
    if len > MAX_PASSWORD {
        return Err(error::validation(format!(
            "La contraseña no puede pasar de {MAX_PASSWORD} caracteres"
        )));
    }
    Ok(())
}

fn client_ip(headers: &HeaderMap, peer: Option<SocketAddr>) -> Option<String> {
    crate::security::request_ip(headers, peer).map(|ip| ip.to_string())
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
        .filter(|v| !v.is_empty())
}

fn build_cookie(cfg: &AuthnConfig, name: &str, value: &str, path: &str, http_only: bool, max_age: Option<i64>) -> HeaderValue {
    let mut c = format!("{name}={value}; Path={path}; SameSite=Lax");
    if http_only {
        c.push_str("; HttpOnly");
    }
    if cfg.cookie_secure {
        c.push_str("; Secure");
    }
    if let Some(m) = max_age {
        c.push_str(&format!("; Max-Age={m}"));
    }
    HeaderValue::from_str(&c).expect("cookie ASCII")
}

/// Cookies de una sesión viva. Sin "Recordarme" son cookies de sesión del navegador.
fn session_cookies(cfg: &AuthnConfig, refresh: &str, remember: bool, ttl_seconds: i64) -> [HeaderValue; 2] {
    let max_age = remember.then_some(ttl_seconds);
    [
        build_cookie(cfg, REFRESH_COOKIE, refresh, &cfg.cookie_path, true, max_age),
        build_cookie(cfg, MARKER_COOKIE, "1", "/", false, max_age),
    ]
}

fn cleared_cookies(cfg: &AuthnConfig) -> [HeaderValue; 2] {
    [
        build_cookie(cfg, REFRESH_COOKIE, "", &cfg.cookie_path, true, Some(0)),
        build_cookie(cfg, MARKER_COOKIE, "", "/", false, Some(0)),
    ]
}

// -------------------------------------------------------------------- servicio

/// Una sesión recién emitida.
pub struct IssuedSession {
    pub access_token: String,
    pub refresh_token: String,
    pub remember: bool,
    pub ttl_seconds: i64,
}

/// Resultado del registro. El token de verificación solo lo usa el correo (y las pruebas).
pub struct Registered {
    pub user_id: Uuid,
    pub verify_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub full_name: String,
    pub captcha_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
    pub remember: Option<bool>,
    pub captcha_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EmailRequest {
    pub email: String,
    pub captcha_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TokenRequest {
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct ResetRequest {
    pub token: String,
    pub password: String,
}

pub async fn register(
    pool: &PgPool,
    cfg: &AuthnConfig,
    req: RegisterRequest,
    ip: Option<&str>,
) -> Result<Registered, ApiError> {
    cfg.verify_captcha(req.captcha_token.as_deref(), ip).await?;
    let name = req.full_name.trim();
    let name_len = name.chars().count();
    if !(2..=80).contains(&name_len) {
        return Err(error::validation("Escribí tu nombre (entre 2 y 80 caracteres)"));
    }
    let email = req.email.trim().to_lowercase();
    if !valid_email(&email) {
        return Err(error::validation("Revisá el correo"));
    }
    check_password(&req.password)?;

    let hash = hash_password(req.password).await?;
    let user_id: Uuid = sqlx::query_scalar("select private.auth_register($1, $2, $3, $4)")
        .bind(&email)
        .bind(name)
        .bind(&hash)
        .bind(cfg.auto_verify_email && !cfg.password_only)
        .fetch_one(pool)
        .await
        .map_err(|err| match &err {
            sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => coded(
                StatusCode::CONFLICT,
                "EMAIL_TAKEN",
                "Ese correo ya tiene cuenta.",
                None,
            ),
            _ => ApiError::from(err),
        })?;

    let verify_token = if !cfg.verification_required() {
        None
    } else {
        let token = random_token();
        sqlx::query("select private.auth_issue_token($1, 'VERIFY', $2, $3)")
            .bind(user_id)
            .bind(token_hash(&token))
            .bind(VERIFY_TTL_MINUTES)
            .execute(pool)
            .await?;
        cfg.send_verification(&email, name, &token).await;
        Some(token)
    };
    Ok(Registered { user_id, verify_token })
}

pub async fn verify_email(pool: &PgPool, token: &str) -> Result<(), ApiError> {
    let user: Option<Uuid> = sqlx::query_scalar("select private.auth_verify_email($1)")
        .bind(token_hash(token.trim()))
        .fetch_one(pool)
        .await?;
    user.map(|_| ()).ok_or_else(invalid_link)
}

fn invalid_link() -> ApiError {
    coded(
        StatusCode::BAD_REQUEST,
        "INVALID_TOKEN",
        "El enlace venció o ya se usó. Pedí uno nuevo.",
        None,
    )
}

#[derive(sqlx::FromRow)]
struct CredentialRow {
    out_user_id: Uuid,
    out_hash: String,
    out_confirmed: bool,
}

async fn new_session(
    pool: &PgPool,
    jwt: &JwtValidator,
    user: Uuid,
    remember: bool,
) -> Result<IssuedSession, ApiError> {
    let refresh = random_token();
    let ttl = if remember { REMEMBER_TTL_SECONDS } else { SESSION_TTL_SECONDS };
    sqlx::query("select private.auth_refresh_issue($1, $2, $3, $4)")
        .bind(user)
        .bind(token_hash(&refresh))
        .bind(ttl)
        .bind(remember)
        .execute(pool)
        .await?;
    Ok(IssuedSession {
        access_token: jwt.issue(user)?,
        refresh_token: refresh,
        remember,
        ttl_seconds: i64::from(ttl),
    })
}

pub async fn login(
    pool: &PgPool,
    cfg: &AuthnConfig,
    jwt: &JwtValidator,
    req: LoginRequest,
    ip: Option<&str>,
    user_agent: Option<&str>,
) -> Result<IssuedSession, ApiError> {
    cfg.verify_captcha(req.captcha_token.as_deref(), ip).await?;
    let email = req.email.trim().to_lowercase();
    if email.is_empty() || req.password.is_empty() || req.password.chars().count() > MAX_PASSWORD {
        return Err(bad_credentials());
    }

    // Bloqueo por intentos fallidos (correo + IP) antes de gastar tiempo en Argon2.
    crate::auth::check_and_record_login_attempt(pool, &email, ip, user_agent, None, None).await?;

    let row: Option<CredentialRow> = sqlx::query_as(
        "select out_user_id, out_hash, out_confirmed from private.auth_credentials($1)",
    )
    .bind(&email)
    .fetch_optional(pool)
    .await?;

    // Con o sin cuenta se verifica una clave: así no se nota por el tiempo.
    let (hash, known) = match &row {
        Some(r) => (r.out_hash.clone(), true),
        None => (dummy_hash().to_string(), false),
    };
    let password_ok = verify_password(req.password, hash).await && known;

    if !password_ok {
        // El quinto fallo seguido ya responde 429 (bloqueo temporal).
        crate::auth::check_and_record_login_attempt(
            pool,
            &email,
            ip,
            user_agent,
            Some(false),
            Some("credenciales"),
        )
        .await?;
        return Err(bad_credentials());
    }
    let row = row.expect("cuenta conocida");
    if !row.out_confirmed && !cfg.password_only {
        return Err(coded(
            StatusCode::FORBIDDEN,
            "EMAIL_NOT_VERIFIED",
            "Confirmá tu correo antes de entrar (revisá tu bandeja).",
            None,
        ));
    }
    crate::auth::check_and_record_login_attempt(pool, &email, ip, user_agent, Some(true), None)
        .await
        .ok();
    new_session(pool, jwt, row.out_user_id, req.remember.unwrap_or(true)).await
}

fn bad_credentials() -> ApiError {
    coded(
        StatusCode::UNAUTHORIZED,
        "INVALID_CREDENTIALS",
        "Email o contraseña incorrectos",
        None,
    )
}

#[derive(sqlx::FromRow)]
struct RotateRow {
    out_user_id: Option<Uuid>,
    out_status: String,
    out_remember: bool,
    out_ttl_seconds: i32,
}

/// Cambia el refresh token por uno nuevo y entrega un acceso fresco.
pub async fn refresh(pool: &PgPool, jwt: &JwtValidator, refresh_token: &str) -> Result<IssuedSession, ApiError> {
    let new_token = random_token();
    let row: RotateRow = sqlx::query_as(
        "select out_user_id, out_status, out_remember, out_ttl_seconds
           from private.auth_refresh_rotate($1, $2)",
    )
    .bind(token_hash(refresh_token))
    .bind(token_hash(&new_token))
    .fetch_one(pool)
    .await?;
    match (row.out_status.as_str(), row.out_user_id) {
        ("OK", Some(user)) => Ok(IssuedSession {
            access_token: jwt.issue(user)?,
            refresh_token: new_token,
            remember: row.out_remember,
            ttl_seconds: i64::from(row.out_ttl_seconds),
        }),
        ("REUSED", _) => {
            tracing::warn!("refresh token reutilizado: se cerró toda la sesión");
            Err(ApiError::Unauthorized)
        }
        _ => Err(ApiError::Unauthorized),
    }
}

pub async fn logout(pool: &PgPool, refresh_token: &str) -> Result<(), ApiError> {
    sqlx::query("select private.auth_refresh_revoke($1)")
        .bind(token_hash(refresh_token))
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct UserByEmail {
    out_user_id: Uuid,
    out_full_name: String,
    out_confirmed: bool,
}

async fn user_by_email(pool: &PgPool, email: &str) -> Result<Option<UserByEmail>, ApiError> {
    Ok(sqlx::query_as(
        "select out_user_id, out_full_name, out_confirmed from private.auth_user_by_email($1)",
    )
    .bind(email)
    .fetch_optional(pool)
    .await?)
}

/// Pide el enlace para restablecer la clave. Siempre responde igual.
/// Devuelve el token solo para que lo usen las pruebas.
pub async fn forgot_password(
    pool: &PgPool,
    cfg: &AuthnConfig,
    req: EmailRequest,
    ip: Option<&str>,
) -> Result<Option<String>, ApiError> {
    cfg.verify_captcha(req.captcha_token.as_deref(), ip).await?;
    let email = req.email.trim().to_lowercase();
    if !valid_email(&email) {
        return Ok(None);
    }
    let Some(user) = user_by_email(pool, &email).await? else {
        return Ok(None);
    };
    let token = random_token();
    sqlx::query("select private.auth_issue_token($1, 'RESET', $2, $3)")
        .bind(user.out_user_id)
        .bind(token_hash(&token))
        .bind(RESET_TTL_MINUTES)
        .execute(pool)
        .await?;
    cfg.send_reset(&email, &user.out_full_name, &token).await;
    Ok(Some(token))
}

/// Reenvía el correo de verificación. Siempre responde igual.
pub async fn resend_verification(
    pool: &PgPool,
    cfg: &AuthnConfig,
    req: EmailRequest,
    ip: Option<&str>,
) -> Result<Option<String>, ApiError> {
    cfg.verify_captcha(req.captcha_token.as_deref(), ip).await?;
    let email = req.email.trim().to_lowercase();
    if !valid_email(&email) {
        return Ok(None);
    }
    let Some(user) = user_by_email(pool, &email).await? else {
        return Ok(None);
    };
    if user.out_confirmed || cfg.password_only {
        return Ok(None);
    }
    let token = random_token();
    sqlx::query("select private.auth_issue_token($1, 'VERIFY', $2, $3)")
        .bind(user.out_user_id)
        .bind(token_hash(&token))
        .bind(VERIFY_TTL_MINUTES)
        .execute(pool)
        .await?;
    cfg.send_verification(&email, &user.out_full_name, &token).await;
    Ok(Some(token))
}

pub async fn reset_password(pool: &PgPool, req: ResetRequest) -> Result<(), ApiError> {
    check_password(&req.password)?;
    let hash = hash_password(req.password).await?;
    let user: Option<Uuid> = sqlx::query_scalar("select private.auth_reset_password($1, $2)")
        .bind(token_hash(req.token.trim()))
        .bind(&hash)
        .fetch_one(pool)
        .await?;
    user.map(|_| ()).ok_or_else(invalid_link)
}

#[derive(sqlx::FromRow)]
struct ProfileRow {
    out_email: String,
    out_full_name: String,
}

// --------------------------------------------------------------------- HTTP

pub fn router() -> Router<AppState> {
    // Los que sirven para adivinar claves o disparar correos llevan límite por IP.
    let limited = Router::new()
        .route("/v1/auth/register", post(register_handler))
        .route("/v1/auth/login", post(login_handler))
        .route("/v1/auth/forgot-password", post(forgot_handler))
        .route("/v1/auth/resend-verification", post(resend_handler))
        .route("/v1/auth/reset-password", post(reset_handler))
        .route("/v1/auth/verify-email", post(verify_handler))
        .layer(
            tower_governor::GovernorLayer::new(crate::security::login_limiter())
                .error_handler(crate::security::too_many),
        );
    Router::new()
        .merge(limited)
        .route("/v1/auth/refresh", post(refresh_handler))
        .route("/v1/auth/logout", post(logout_handler))
        .route("/v1/auth/me", get(me_handler))
}

type Peer = Option<Extension<ConnectInfo<SocketAddr>>>;

fn peer_addr(peer: Peer) -> Option<SocketAddr> {
    peer.map(|c| (c.0).0)
}

fn session_response(cfg: &AuthnConfig, s: IssuedSession) -> Response {
    let cookies = session_cookies(cfg, &s.refresh_token, s.remember, s.ttl_seconds);
    let headers = AppendHeaders(cookies.into_iter().map(|c| (SET_COOKIE, c)));
    (
        headers,
        Json(json!({
            "access_token": s.access_token,
            "token_type": "Bearer",
            "expires_in": ACCESS_TTL_SECONDS,
        })),
    )
        .into_response()
}

fn clear_response(cfg: &AuthnConfig, status: StatusCode) -> Response {
    let headers = AppendHeaders(cleared_cookies(cfg).into_iter().map(|c| (SET_COOKIE, c)));
    (status, headers).into_response()
}

async fn register_handler(
    State(state): State<AppState>,
    peer: Peer,
    headers: HeaderMap,
    Body(req): Body<RegisterRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    let ip = client_ip(&headers, peer_addr(peer));
    register(&state.pool, &state.authn, req, ip.as_deref()).await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "status": "ok", "verification_required": state.authn.verification_required() })),
    ))
}

async fn login_handler(
    State(state): State<AppState>,
    peer: Peer,
    headers: HeaderMap,
    Body(req): Body<LoginRequest>,
) -> Result<Response, ApiError> {
    let ip = client_ip(&headers, peer_addr(peer));
    let ua = headers.get("user-agent").and_then(|h| h.to_str().ok());
    let session = login(&state.pool, &state.authn, &state.jwt, req, ip.as_deref(), ua).await?;
    Ok(session_response(&state.authn, session))
}

async fn refresh_handler(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let Some(token) = cookie_value(&headers, REFRESH_COOKIE) else {
        return Err(ApiError::Unauthorized);
    };
    match refresh(&state.pool, &state.jwt, &token).await {
        Ok(session) => Ok(session_response(&state.authn, session)),
        // Sesión inválida: se limpian las cookies para que el navegador no insista.
        Err(ApiError::Unauthorized) => Ok(clear_response(&state.authn, StatusCode::UNAUTHORIZED)),
        Err(err) => Err(err),
    }
}

async fn logout_handler(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    if let Some(token) = cookie_value(&headers, REFRESH_COOKIE) {
        logout(&state.pool, &token).await?;
    }
    Ok(clear_response(&state.authn, StatusCode::NO_CONTENT))
}

async fn forgot_handler(
    State(state): State<AppState>,
    peer: Peer,
    headers: HeaderMap,
    Body(req): Body<EmailRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let ip = client_ip(&headers, peer_addr(peer));
    forgot_password(&state.pool, &state.authn, req, ip.as_deref()).await?;
    Ok(Json(json!({ "status": "ok" })))
}

async fn resend_handler(
    State(state): State<AppState>,
    peer: Peer,
    headers: HeaderMap,
    Body(req): Body<EmailRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let ip = client_ip(&headers, peer_addr(peer));
    resend_verification(&state.pool, &state.authn, req, ip.as_deref()).await?;
    Ok(Json(json!({ "status": "ok" })))
}

async fn reset_handler(
    State(state): State<AppState>,
    Body(req): Body<ResetRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    reset_password(&state.pool, req).await?;
    Ok(Json(json!({ "status": "ok" })))
}

async fn verify_handler(
    State(state): State<AppState>,
    Body(req): Body<TokenRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    verify_email(&state.pool, &req.token).await?;
    Ok(Json(json!({ "status": "ok" })))
}

async fn me_handler(State(state): State<AppState>, user: AuthUser) -> Result<Json<serde_json::Value>, ApiError> {
    let row: Option<ProfileRow> =
        sqlx::query_as("select out_email, out_full_name from private.auth_profile($1)")
            .bind(user.claims.sub)
            .fetch_optional(&state.pool)
            .await?;
    let row = row.ok_or(ApiError::Unauthorized)?;
    Ok(Json(json!({ "email": row.out_email, "full_name": row.out_full_name })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_only_does_not_assert_mailbox_ownership() {
        crate::auth::init_crypto();
        let mut cfg = AuthnConfig::for_tests();
        assert!(cfg.verification_required());
        cfg.password_only = true;
        assert!(!cfg.verification_required());
        assert!(!cfg.auto_verify_email);
    }

    #[test]
    fn tokens_are_random_and_hashed() {
        let a = random_token();
        let b = random_token();
        assert_ne!(a, b);
        assert!(a.len() >= 43);
        let h = token_hash(&a);
        assert_eq!(h.len(), 64);
        assert_ne!(h, a);
        assert_eq!(h, token_hash(&a));
    }

    #[test]
    fn email_and_password_rules() {
        assert!(valid_email("maria@negocio.com"));
        assert!(!valid_email("sin-arroba.com"));
        assert!(!valid_email("a b@c.com"));
        assert!(!valid_email("@c.com"));
        assert!(!valid_email("a@c"));
        assert!(check_password("1234567").is_err());
        assert!(check_password("12345678").is_ok());
        assert!(check_password(&"a".repeat(129)).is_err());
    }

    #[test]
    fn reads_the_refresh_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(COOKIE, HeaderValue::from_static("otra=1; nexa_rt=abc123; nexa_sid=1"));
        assert_eq!(cookie_value(&headers, REFRESH_COOKIE).as_deref(), Some("abc123"));
        assert_eq!(cookie_value(&headers, "falta"), None);
    }

    #[test]
    fn session_cookies_are_http_only_and_scoped() {
        let cfg = AuthnConfig::for_tests();
        let [rt, sid] = session_cookies(&cfg, "tok", true, 100);
        let rt = rt.to_str().unwrap();
        assert!(rt.starts_with("nexa_rt=tok;"));
        assert!(rt.contains("HttpOnly") && rt.contains("Path=/api/v1/auth") && rt.contains("Max-Age=100"));
        let sid = sid.to_str().unwrap();
        assert!(sid.contains("Path=/") && !sid.contains("HttpOnly"));
        // Sin "Recordarme": cookie de sesión del navegador (sin Max-Age).
        let [rt, _] = session_cookies(&cfg, "tok", false, 100);
        assert!(!rt.to_str().unwrap().contains("Max-Age"));
    }

    #[test]
    fn html_in_names_is_escaped() {
        assert_eq!(escape_html("<b>\"x\"</b>"), "&lt;b&gt;&quot;x&quot;&lt;/b&gt;");
    }

    #[tokio::test]
    async fn password_hashes_verify_and_differ() {
        let h1 = hash_password("clave-segura-1".into()).await.unwrap();
        let h2 = hash_password("clave-segura-1".into()).await.unwrap();
        assert_ne!(h1, h2, "la sal es distinta en cada hash");
        assert!(h1.starts_with("$argon2"));
        assert!(verify_password("clave-segura-1".into(), h1.clone()).await);
        assert!(!verify_password("otra-clave".into(), h1).await);
        assert!(!dummy_hash().is_empty());
    }

    #[tokio::test]
    async fn authn_end_to_end() {
        crate::auth::init_crypto();
        let Some(app) = crate::test_support::app_pool().await else {
            return;
        };
        let cfg = AuthnConfig::for_tests();
        let jwt = JwtValidator::for_tests();
        let email = format!("authn-{}@itest.local", Uuid::new_v4());

        // 1. Registro + correo duplicado 409.
        let reg = register(
            &app,
            &cfg,
            RegisterRequest {
                email: email.clone(),
                password: "clave-inicial-1".into(),
                full_name: "María López".into(),
                captcha_token: None,
            },
            Some("10.0.0.1"),
        )
        .await
        .expect("register");
        let verify_tok = reg.verify_token.expect("token de verificación");

        let dup = register(
            &app,
            &cfg,
            RegisterRequest {
                email: email.to_uppercase(),
                password: "clave-inicial-1".into(),
                full_name: "Duplicada".into(),
                captcha_token: None,
            },
            Some("10.0.0.1"),
        )
        .await;
        assert!(dup.is_err(), "correo duplicado debe fallar");

        // 2. Login antes de verificar: 403 EMAIL_NOT_VERIFIED.
        let unverified = login(
            &app,
            &cfg,
            &jwt,
            LoginRequest {
                email: email.clone(),
                password: "clave-inicial-1".into(),
                remember: Some(true),
                captcha_token: None,
            },
            Some("10.0.0.1"),
            Some("test-agent"),
        )
        .await;
        assert!(unverified.is_err());
        let mut direct = cfg.clone();
        direct.password_only = true;
        for (password, expected) in [("incorrecta", false), ("clave-inicial-1", true)] {
            let result = login(
                &app,
                &direct,
                &jwt,
                LoginRequest {
                    email: email.clone(),
                    password: password.into(),
                    remember: Some(false),
                    captcha_token: None,
                },
                Some("10.0.0.2"),
                Some("test-agent"),
            )
            .await;
            assert_eq!(result.is_ok(), expected);
        }
        assert!(!user_by_email(&app, &email).await.unwrap().unwrap().out_confirmed);

        // 3. Verificar correo (y un segundo uso del mismo enlace falla).
        verify_email(&app, &verify_tok).await.expect("verify_email");
        assert!(verify_email(&app, &verify_tok).await.is_err());

        // 4. Login exitoso + JWT válido.
        let s1 = login(
            &app,
            &cfg,
            &jwt,
            LoginRequest {
                email: email.clone(),
                password: "clave-inicial-1".into(),
                remember: Some(true),
                captcha_token: None,
            },
            Some("10.0.0.1"),
            Some("test-agent"),
        )
        .await
        .expect("login");
        assert_eq!(jwt.validate(&s1.access_token).unwrap().sub, reg.user_id);

        // 5. Refresh rotativo y detección de reuso (revoca toda la familia).
        let s2 = refresh(&app, &jwt, &s1.refresh_token)
            .await
            .expect("refresh 1");
        assert_ne!(s1.refresh_token, s2.refresh_token);
        assert!(refresh(&app, &jwt, &s1.refresh_token).await.is_err());
        assert!(
            refresh(&app, &jwt, &s2.refresh_token).await.is_err(),
            "el reuso del token viejo debe revocar toda la familia"
        );

        // 6. Nueva sesión + forgot_password + reset_password revoca sesiones previas.
        let s3 = login(
            &app,
            &cfg,
            &jwt,
            LoginRequest {
                email: email.clone(),
                password: "clave-inicial-1".into(),
                remember: Some(false),
                captcha_token: None,
            },
            Some("10.0.0.1"),
            Some("test-agent"),
        )
        .await
        .expect("login 2");
        let reset_tok = forgot_password(
            &app,
            &cfg,
            EmailRequest {
                email: email.clone(),
                captcha_token: None,
            },
            Some("10.0.0.1"),
        )
        .await
        .expect("forgot")
        .expect("reset token");
        reset_password(
            &app,
            ResetRequest {
                token: reset_tok,
                password: "clave-nueva-2".into(),
            },
        )
        .await
        .expect("reset");
        assert!(refresh(&app, &jwt, &s3.refresh_token).await.is_err());

        // 7. Clave vieja rechazada; clave nueva entra y logout revoca la sesión.
        assert!(
            login(
                &app,
                &cfg,
                &jwt,
                LoginRequest {
                    email: email.clone(),
                    password: "clave-inicial-1".into(),
                    remember: Some(true),
                    captcha_token: None,
                },
                Some("10.0.0.2"),
                None,
            )
            .await
            .is_err()
        );
        let s4 = login(
            &app,
            &cfg,
            &jwt,
            LoginRequest {
                email: email.clone(),
                password: "clave-nueva-2".into(),
                remember: Some(true),
                captcha_token: None,
            },
            Some("10.0.0.2"),
            None,
        )
        .await
        .expect("login nueva clave");
        logout(&app, &s4.refresh_token).await.expect("logout");
        assert!(refresh(&app, &jwt, &s4.refresh_token).await.is_err());
    }
}
