use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::Utc;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use domain::user::models::UserRole;

pub const ACCESS_TOKEN_LIFETIME: Duration = Duration::from_secs(60 * 60);

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug)]
pub enum JwtError {
    Malformed,
    InvalidSignature,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub role: UserRole,
    pub exp: i64,
}

pub fn new_claims(user_id: &str, role: UserRole) -> Claims {
    Claims {
        sub: user_id.to_owned(),
        role,
        exp: (Utc::now() + ACCESS_TOKEN_LIFETIME).timestamp(),
    }
}

pub fn encode(claims: &Claims, secret: &[u8]) -> Result<String, JwtError> {
    let header = serde_json::json!({
        "alg": "HS256",
        "typ": "JWT",
    });

    let header_segment =
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).map_err(|_| JwtError::Malformed)?);
    let payload_segment =
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(claims).map_err(|_| JwtError::Malformed)?);
    let signing_input = format!("{header_segment}.{payload_segment}");

    let mut mac = HmacSha256::new_from_slice(secret).unwrap();
    mac.update(signing_input.as_bytes());
    let signature_segment = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

    Ok(format!("{signing_input}.{signature_segment}"))
}

pub fn decode(token: &str, secret: &[u8]) -> Result<Claims, JwtError> {
    let mut segments = token.split('.');

    let Some(header_segment) = segments.next() else {
        return Err(JwtError::Malformed);
    };
    let Some(payload_segment) = segments.next() else {
        return Err(JwtError::Malformed);
    };
    let Some(signature_segment) = segments.next() else {
        return Err(JwtError::Malformed);
    };
    if segments.next().is_some() {
        return Err(JwtError::Malformed);
    }

    let signature = URL_SAFE_NO_PAD
        .decode(signature_segment)
        .map_err(|_| JwtError::Malformed)?;
    let signing_input = format!("{header_segment}.{payload_segment}");

    let mut mac = HmacSha256::new_from_slice(secret).unwrap();
    mac.update(signing_input.as_bytes());
    mac.verify_slice(&signature)
        .map_err(|_| JwtError::InvalidSignature)?;

    let payload = URL_SAFE_NO_PAD
        .decode(payload_segment)
        .map_err(|_| JwtError::Malformed)?;
    let claims: Claims = serde_json::from_slice(&payload).map_err(|_| JwtError::Malformed)?;

    if claims.exp < Utc::now().timestamp() {
        return Err(JwtError::Expired);
    }

    Ok(claims)
}

pub fn decode_bearer(auth_header: Option<&str>, secret: &[u8]) -> Result<Option<Claims>, JwtError> {
    let Some(auth_header) = auth_header else {
        return Ok(None);
    };

    let Some(token) = auth_header.strip_prefix("Bearer ") else {
        return Err(JwtError::Malformed);
    };

    Ok(Some(decode(token, secret)?))
}
