use crate::audit::{log_security_denial, SecurityDenialEntry};
use crate::domain::dates::now_utc_rfc3339;
use crate::errors::{ApiResult, AppError};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::http::{HeaderMap, StatusCode};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Sqlite, SqlitePool, Transaction};
use uuid::Uuid;

pub const SESSION_COOKIE_NAME: &str = "chairbook_session";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthContext {
    pub session_id: String,
    pub user_id: String,
    pub username: String,
    pub full_name: String,
    pub role: String,
    pub can_sign_clinical: bool,
    pub is_practitioner: bool,
    pub registration_number: String,
    pub registration_council: String,
    pub active_branch_id: String,
    pub all_branches_access: bool,
    pub allowed_branch_ids: Vec<String>,
    pub csrf_token: String,
    pub channel: String,
    pub is_locked: bool,
    pub correlation_id: String,
}

impl AuthContext {
    pub fn has_clinical_read(&self) -> bool {
        matches!(self.role.as_str(), "dentist" | "assistant" | "clinic_owner")
    }

    pub fn has_clinical_write(&self) -> bool {
        matches!(self.role.as_str(), "dentist")
            || (self.role == "clinic_owner" && self.is_practitioner)
    }

    pub fn has_signing_rights(&self) -> bool {
        self.can_sign_clinical
            && (self.role == "dentist" || (self.role == "clinic_owner" && self.is_practitioner))
    }

    pub fn has_billing_read(&self) -> bool {
        matches!(
            self.role.as_str(),
            "billing" | "clinic_owner" | "dentist" | "receptionist" | "auditor"
        )
    }

    pub fn has_billing_write(&self) -> bool {
        matches!(self.role.as_str(), "billing" | "clinic_owner" | "receptionist")
    }

    pub fn has_setup_write(&self) -> bool {
        matches!(self.role.as_str(), "clinic_owner" | "admin_only")
    }

    pub fn has_audit_read(&self) -> bool {
        matches!(self.role.as_str(), "clinic_owner" | "auditor" | "admin_only")
    }

    pub fn has_buyer_access(&self) -> bool {
        matches!(self.role.as_str(), "buyer" | "clinic_owner")
    }

    pub fn has_vendor_access(&self) -> bool {
        self.role == "vendor"
    }

    pub fn can_access_branch(&self, branch_id: &str) -> bool {
        self.all_branches_access || self.allowed_branch_ids.iter().any(|b| b == branch_id)
    }

    pub async fn require_branch(&self, pool: &SqlitePool, branch_id: &str, endpoint: &str) -> ApiResult<()> {
        if self.can_access_branch(branch_id) {
            return Ok(());
        }
        log_security_denial(
            pool,
            SecurityDenialEntry {
                actor_id: Some(self.user_id.clone()),
                actor_role: self.role.clone(),
                branch_id: Some(branch_id.to_string()),
                endpoint: endpoint.to_string(),
                error_code: "BRANCH_SCOPE_DENIED".to_string(),
                safe_reason: "User attempted cross-branch access without assignment".to_string(),
                correlation_id: self.correlation_id.clone(),
            },
        )
        .await;
        Err(AppError::forbidden(
            "BRANCH_SCOPE_DENIED",
            "This record belongs to another branch you are not assigned to.",
        ))
    }

    pub async fn require_clinical_read(&self, pool: &SqlitePool, endpoint: &str) -> ApiResult<()> {
        if self.has_clinical_read() {
            return Ok(());
        }
        log_security_denial(
            pool,
            SecurityDenialEntry {
                actor_id: Some(self.user_id.clone()),
                actor_role: self.role.clone(),
                branch_id: Some(self.active_branch_id.clone()),
                endpoint: endpoint.to_string(),
                error_code: "CLINICAL_ACCESS_DENIED".to_string(),
                safe_reason: format!("Role '{}' denied clinical record access", self.role),
                correlation_id: self.correlation_id.clone(),
            },
        )
        .await;
        Err(AppError::forbidden(
            "CLINICAL_ACCESS_DENIED",
            "Clinical notes, odontogram details, and clinical attachments are restricted to authorized clinical staff. Ask a dentist for a non-clinical summary if needed.",
        ))
    }

    pub async fn require_signing(&self, pool: &SqlitePool, endpoint: &str) -> ApiResult<()> {
        if self.has_signing_rights() {
            return Ok(());
        }
        log_security_denial(
            pool,
            SecurityDenialEntry {
                actor_id: Some(self.user_id.clone()),
                actor_role: self.role.clone(),
                branch_id: Some(self.active_branch_id.clone()),
                endpoint: endpoint.to_string(),
                error_code: "SIGNING_DENIED".to_string(),
                safe_reason: format!("Role '{}' denied clinical signing", self.role),
                correlation_id: self.correlation_id.clone(),
            },
        )
        .await;
        Err(AppError::forbidden(
            "SIGNING_DENIED",
            "Only an authorized practitioner with signing rights can sign clinical notes or documents.",
        ))
    }

    pub async fn require_role(
        &self,
        pool: &SqlitePool,
        allowed: &[&str],
        endpoint: &str,
    ) -> ApiResult<()> {
        if allowed.contains(&self.role.as_str()) {
            return Ok(());
        }
        log_security_denial(
            pool,
            SecurityDenialEntry {
                actor_id: Some(self.user_id.clone()),
                actor_role: self.role.clone(),
                branch_id: Some(self.active_branch_id.clone()),
                endpoint: endpoint.to_string(),
                error_code: "PERMISSION_DENIED".to_string(),
                safe_reason: format!("Role '{}' lacks permission for endpoint", self.role),
                correlation_id: self.correlation_id.clone(),
            },
        )
        .await;
        Err(AppError::forbidden(
            "PERMISSION_DENIED",
            format!(
                "Your role ({}) does not have permission for this action. Contact an authorized user ({}).",
                self.role,
                allowed.join(", ")
            ),
        ))
    }

    pub fn session_ref(&self) -> String {
        self.session_id.chars().take(8).collect()
    }
}

pub fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let parsed = match PasswordHash::new(hash) {
        Ok(p) => p,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn generate_opaque_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let cookie_header = headers.get("cookie")?.to_str().ok()?;
    for part in cookie_header.split(';') {
        let mut kv = part.trim().splitn(2, '=');
        let k = kv.next()?.trim();
        let v = kv.next()?.trim();
        if k == name && !v.is_empty() {
            return Some(v.to_string());
        }
    }
    None
}

pub fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    let auth = headers.get("authorization")?.to_str().ok()?;
    auth.strip_prefix("Bearer ")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn extract_correlation_id(headers: &HeaderMap) -> String {
    headers
        .get("x-correlation-id")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| Uuid::new_v4().to_string())
}

pub fn extract_idempotency_key(headers: &HeaderMap) -> Option<String> {
    headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub async fn authenticate_request(
    pool: &SqlitePool,
    headers: &HeaderMap,
    require_csrf: bool,
    allow_locked: bool,
) -> ApiResult<AuthContext> {
    let correlation_id = extract_correlation_id(headers);
    let (raw_token, via_cookie) = if let Some(bearer) = extract_bearer(headers) {
        (bearer, false)
    } else if let Some(cookie) = extract_cookie(headers, SESSION_COOKIE_NAME) {
        (cookie, true)
    } else {
        return Err(AppError::unauthorized("AUTH_REQUIRED", "Please sign in to continue."));
    };

    let token_hash = sha256_hex(&raw_token);
    let now = now_utc_rfc3339();

    #[derive(sqlx::FromRow)]
    struct SessionRow {
        id: String,
        user_id: String,
        username: String,
        full_name: String,
        role: String,
        registration_number: String,
        can_sign_clinical: i64,
        is_practitioner: i64,
        registration_council: String,
        csrf_token: String,
        active_branch_id: Option<String>,
        all_branches_access: i64,
        default_branch_id: Option<String>,
        channel: String,
        expires_at: String,
        is_locked: i64,
        revoked_at: String,
    }
    let row: Option<SessionRow> = sqlx::query_as(
        "SELECT s.id, s.user_id, u.username, u.full_name, u.role, u.registration_number,
                u.can_sign_clinical, u.is_practitioner, u.registration_council,
                s.csrf_token, s.active_branch_id, u.all_branches_access, u.default_branch_id,
                s.channel, s.expires_at, s.is_locked, COALESCE(s.revoked_at, '') AS revoked_at
         FROM sessions s
         JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND u.active = 1",
    )
    .bind(&token_hash)
    .fetch_optional(pool)
    .await?;

    let s = row.ok_or_else(|| AppError::unauthorized("AUTH_REQUIRED", "Session invalid or expired."))?;
    let (
        session_id, user_id, username, full_name, role, registration_number,
        can_sign_clinical, is_practitioner, registration_council,
        csrf_token, active_branch_opt, all_branches_access, default_branch_opt,
        channel, expires_at, is_locked, revoked_at,
    ) = (
        s.id, s.user_id, s.username, s.full_name, s.role, s.registration_number,
        s.can_sign_clinical, s.is_practitioner, s.registration_council,
        s.csrf_token, s.active_branch_id, s.all_branches_access, s.default_branch_id,
        s.channel, s.expires_at, s.is_locked, s.revoked_at,
    );

    if !revoked_at.is_empty() || expires_at < now {
        return Err(AppError::unauthorized("AUTH_REQUIRED", "Session expired. Please sign in again."));
    }

    if is_locked == 1 && !allow_locked {
        return Err(AppError::new(
            StatusCode::LOCKED,
            "AUTH_LOCKED",
            "Your session is locked. Enter your password to unlock.",
        ));
    }

    if require_csrf && via_cookie {
        let provided = headers
            .get("x-csrf-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if provided != csrf_token {
            return Err(AppError::forbidden(
                "CSRF_INVALID",
                "Security token missing or mismatch. Refresh the page and retry.",
            ));
        }
    }

    let allowed_branch_ids: Vec<String> = if all_branches_access == 1 {
        sqlx::query_scalar("SELECT id FROM branches WHERE active = 1 ORDER BY is_primary DESC, name ASC")
            .fetch_all(pool)
            .await?
    } else {
        sqlx::query_scalar("SELECT branch_id FROM user_branches WHERE user_id = ?")
            .bind(&user_id)
            .fetch_all(pool)
            .await?
    };

    let active_branch_id = active_branch_opt
        .or(default_branch_opt)
        .or_else(|| allowed_branch_ids.first().cloned())
        .unwrap_or_default();

    // Update last_seen best effort
    let _ = sqlx::query("UPDATE sessions SET last_seen_at = ? WHERE id = ?")
        .bind(&now)
        .bind(&session_id)
        .execute(pool)
        .await;

    Ok(AuthContext {
        session_id,
        user_id,
        username,
        full_name,
        role,
        can_sign_clinical: can_sign_clinical == 1,
        is_practitioner: is_practitioner == 1,
        registration_number,
        registration_council,
        active_branch_id,
        all_branches_access: all_branches_access == 1,
        allowed_branch_ids,
        csrf_token,
        channel,
        is_locked: is_locked == 1,
        correlation_id,
    })
}

/// Checks idempotency table inside an open transaction. Returns Some(cached_json) if exact replay.
pub async fn check_idempotency(
    tx: &mut Transaction<'_, Sqlite>,
    key: &str,
    user_id: &str,
    endpoint: &str,
    payload_hash: &str,
) -> ApiResult<Option<(u16, String)>> {
    let row: Option<(String, String, String, i64, String)> = sqlx::query_as(
        "SELECT user_id, endpoint, payload_hash, status_code, response_json
         FROM idempotency_keys WHERE idempotency_key = ?",
    )
    .bind(key)
    .fetch_optional(&mut **tx)
    .await?;

    if let Some((orig_user, orig_ep, orig_hash, status_code, response_json)) = row {
        if orig_user != user_id || orig_ep != endpoint || orig_hash != payload_hash {
            return Err(AppError::conflict(
                "IDEMPOTENCY_CONFLICT",
                "This idempotency key was already used for a different request payload.",
            ));
        }
        return Ok(Some((status_code as u16, response_json)));
    }
    Ok(None)
}

pub async fn store_idempotency(
    tx: &mut Transaction<'_, Sqlite>,
    key: &str,
    user_id: &str,
    endpoint: &str,
    payload_hash: &str,
    status_code: u16,
    response_json: &str,
    entity_id: Option<&str>,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO idempotency_keys
         (idempotency_key, user_id, endpoint, payload_hash, status_code, response_json, entity_id, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(key)
    .bind(user_id)
    .bind(endpoint)
    .bind(payload_hash)
    .bind(status_code as i64)
    .bind(response_json)
    .bind(entity_id)
    .bind(now_utc_rfc3339())
    .execute(&mut **tx)
    .await?;
    Ok(())
}
