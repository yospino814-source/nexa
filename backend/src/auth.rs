use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use std::sync::Once;
use uuid::Uuid;

use crate::AppState;
use crate::error::ApiError;

/// Emisor y audiencia de los tokens que firma Nexa.
const ISSUER: &str = "nexa";
const AUDIENCE: &str = "authenticated";

/// Vida del token de acceso. El navegador lo renueva con el refresh token.
pub const ACCESS_TTL_SECONDS: i64 = 15 * 60;

/// Largo mínimo del secreto de firma (bytes).
const MIN_SECRET_LEN: usize = 32;

/// Claims relevantes del token de acceso.
#[derive(Debug, Clone, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    #[serde(default)]
    pub app_metadata: serde_json::Value,
}

impl Claims {
    pub fn tenant_id(&self) -> Option<Uuid> {
        self.meta_uuid("tenant_id")
    }

    pub fn branch_id(&self) -> Option<Uuid> {
        self.meta_uuid("branch_id")
    }

    fn meta_uuid(&self, key: &str) -> Option<Uuid> {
        self.app_metadata
            .get(key)
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse().ok())
    }
}

/// Contenido completo del JWT (lo que se firma y se valida).
#[derive(Debug, Serialize, Deserialize)]
struct TokenClaims {
    sub: Uuid,
    iss: String,
    aud: String,
    iat: i64,
    exp: i64,
    #[serde(default)]
    app_metadata: serde_json::Value,
}

/// Instala una vez el proveedor criptografico de jsonwebtoken.
pub fn init_crypto() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        jsonwebtoken::crypto::rust_crypto::DEFAULT_PROVIDER
            .install_default()
            .expect("install jsonwebtoken crypto provider");
    });
}

/// Firma y valida los tokens de acceso de Nexa (HS256 con un secreto propio).
#[derive(Clone)]
pub struct JwtValidator {
    encoding: EncodingKey,
    decoding: DecodingKey,
}

impl JwtValidator {
    /// Falla si el secreto es corto: un secreto débil deja falsificar sesiones.
    pub fn new(secret: &str) -> anyhow::Result<Self> {
        if secret.len() < MIN_SECRET_LEN {
            anyhow::bail!("AUTH_JWT_SECRET debe tener al menos {MIN_SECRET_LEN} caracteres");
        }
        Ok(Self::from_secret(secret))
    }

    fn from_secret(secret: &str) -> Self {
        Self {
            encoding: EncodingKey::from_secret(secret.as_bytes()),
            decoding: DecodingKey::from_secret(secret.as_bytes()),
        }
    }

    /// Secreto fijo para las pruebas.
    #[cfg(test)]
    pub fn for_tests() -> Self {
        init_crypto();
        Self::from_secret("secreto-solo-para-pruebas-0123456789abcdef")
    }

    /// Token de acceso para un usuario, con la vida indicada en segundos.
    pub fn issue_with_ttl(&self, user: Uuid, ttl_seconds: i64) -> Result<String, ApiError> {
        let now = chrono::Utc::now().timestamp();
        let claims = TokenClaims {
            sub: user,
            iss: ISSUER.to_string(),
            aud: AUDIENCE.to_string(),
            iat: now,
            exp: now + ttl_seconds,
            app_metadata: serde_json::json!({}),
        };
        encode(&Header::new(Algorithm::HS256), &claims, &self.encoding).map_err(|err| {
            tracing::error!(%err, "no se pudo firmar el token");
            ApiError::Unauthorized
        })
    }

    /// Token de acceso con la vida normal.
    pub fn issue(&self, user: Uuid) -> Result<String, ApiError> {
        self.issue_with_ttl(user, ACCESS_TTL_SECONDS)
    }

    pub fn validate(&self, token: &str) -> Result<Claims, ApiError> {
        // Solo HS256: nada de `alg: none` ni de otros algoritmos.
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_audience(&[AUDIENCE]);
        validation.set_issuer(&[ISSUER]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        validation.leeway = 5;
        let data = decode::<TokenClaims>(token, &self.decoding, &validation)
            .map_err(|_| ApiError::Unauthorized)?;
        Ok(Claims {
            sub: data.claims.sub,
            app_metadata: data.claims.app_metadata,
        })
    }
}

/// Extractor que exige un token valido y expone los claims.
pub struct AuthUser {
    pub claims: Claims,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|h| h.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthorized)?;
        let claims = state.jwt.validate(token)?;
        Ok(AuthUser { claims })
    }
}

/// Registra o comprueba un intento de login para un correo.
/// Si en los últimos 15 minutos hay 5 o más fallos para ese correo, responde error 429 TooManyRequests.
pub async fn check_and_record_login_attempt(
    pool: &sqlx::PgPool,
    email: &str,
    ip: Option<&str>,
    user_agent: Option<&str>,
    success: Option<bool>,
    reason: Option<&str>,
) -> Result<i64, ApiError> {
    let email = email.trim().to_lowercase();
    if email.is_empty() {
        return Err(crate::error::validation("email is required"));
    }

    // La tabla no admite escrituras directas del rol de la API: se usa la
    // función security definer de la migración 20261102000300.
    let count: i32 = sqlx::query_scalar("select private.record_login_attempt($1, $2, $3, $4, $5)")
        .bind(&email)
        .bind(ip)
        .bind(user_agent)
        .bind(success)
        .bind(reason)
        .fetch_one(pool)
        .await?;
    let count = i64::from(count);

    if count >= 5 {
        return Err(crate::error::too_many_requests(
            "demasiados intentos fallidos en los últimos 15 minutos",
        ));
    }

    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_and_validates_a_token() {
        init_crypto();
        let jwt = JwtValidator::for_tests();
        let user = Uuid::new_v4();
        let token = jwt.issue(user).unwrap();
        let claims = jwt.validate(&token).unwrap();
        assert_eq!(claims.sub, user);
        assert!(claims.tenant_id().is_none());
    }

    #[test]
    fn rejects_expired_tampered_and_foreign_tokens() {
        init_crypto();
        let jwt = JwtValidator::for_tests();
        let user = Uuid::new_v4();

        // Vencido (más allá de la tolerancia de reloj).
        let expired = jwt.issue_with_ttl(user, -120).unwrap();
        assert!(jwt.validate(&expired).is_err());

        // Alterado: se cambia el contenido sin volver a firmar.
        let good = jwt.issue(user).unwrap();
        let mut parts: Vec<&str> = good.split('.').collect();
        let other = jwt.issue(Uuid::new_v4()).unwrap();
        let other_payload = other.split('.').nth(1).unwrap().to_string();
        parts[1] = &other_payload;
        assert!(jwt.validate(&parts.join(".")).is_err());

        // Firmado con otro secreto.
        let foreign = JwtValidator::new("otro-secreto-distinto-de-32-caracteres-o-mas")
            .unwrap()
            .issue(user)
            .unwrap();
        assert!(jwt.validate(&foreign).is_err());

        assert!(jwt.validate("no-es-un-jwt").is_err());
    }

    #[test]
    fn short_secrets_are_refused() {
        assert!(JwtValidator::new("corto").is_err());
    }
}
