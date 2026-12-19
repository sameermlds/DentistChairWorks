use crate::audit::{log_audit_pool, log_security_denial, AuditEntry, SecurityDenialEntry};
use crate::auth::{
    authenticate_request, generate_opaque_token, sha256_hex, verify_password, SESSION_COOKIE_NAME,
};
use crate::domain::dates::now_utc_rfc3339;
use crate::errors::{ApiResult, AppError};
use crate::licensing::get_enabled_modules;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::{Json};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    #[serde(default = "default_channel")]
    pub channel: String,
    #[serde(default = "default_device")]
    pub device_label: String,
}

fn default_channel() -> String {
    "web".to_string()
}
fn default_device() -> String {
    "browser".to_string()
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> ApiResult<Response> {
    let pool = state.db().await;
    let uname = req.username.trim().to_lowercase();
    if uname.is_empty() || req.password.is_empty() {
        return Err(AppError::validation("username", "Enter both username and password."));
    }
    let now = now_utc_rfc3339();
    let row: Option<(
        String, String, String, String, String, i64, i64, Option<String>, i64,
        i64, Option<String>, i64,
    )> = sqlx::query_as(
        "SELECT id, username, full_name, password_hash, role, can_sign_clinical, is_practitioner,
                default_branch_id, all_branches_access, failed_login_attempts, locked_until, active
         FROM users WHERE LOWER(username) = ?",
    )
    .bind(&uname)
    .fetch_optional(&pool)
    .await?;

    let (
        uid, username, full_name, pw_hash, role, can_sign, is_prac, def_branch,
        all_b, fails, locked_until, active,
    ) = match row {
        Some(r) => r,
        None => {
            log_security_denial(
                &pool,
                SecurityDenialEntry {
                    actor_id: None,
                    actor_role: "anonymous".into(),
                    branch_id: None,
                    endpoint: "POST /api/v1/auth/login".into(),
                    error_code: "AUTH_INVALID_CREDENTIALS".into(),
                    safe_reason: "Unknown username attempted".into(),
                    correlation_id: Uuid::new_v4().to_string(),
                },
            )
            .await;
            return Err(AppError::unauthorized(
                "AUTH_INVALID_CREDENTIALS",
                "Username or password is incorrect.",
            ));
        }
    };

    if active != 1 {
        return Err(AppError::unauthorized("AUTH_INVALID_CREDENTIALS", "This user account is inactive."));
    }

    if let Some(ref until) = locked_until {
        if until.as_str() > now.as_str() {
            return Err(AppError::new(
                StatusCode::LOCKED,
                "AUTH_LOCKED",
                "Account temporarily locked after repeated failed attempts. Try again in a few minutes.",
            ));
        }
    }

    if !verify_password(&req.password, &pw_hash) {
        let new_fails = fails + 1;
        let lock_val = if new_fails >= 5 {
            Some((Utc::now() + Duration::minutes(5)).to_rfc3339())
        } else {
            None
        };
        let _ = sqlx::query("UPDATE users SET failed_login_attempts = ?, locked_until = ? WHERE id = ?")
            .bind(new_fails)
            .bind(lock_val)
            .bind(&uid)
            .execute(&pool)
            .await;
        log_security_denial(
            &pool,
            SecurityDenialEntry {
                actor_id: Some(uid),
                actor_role: role,
                branch_id: def_branch,
                endpoint: "POST /api/v1/auth/login".into(),
                error_code: "AUTH_INVALID_CREDENTIALS".into(),
                safe_reason: "Invalid password".into(),
                correlation_id: Uuid::new_v4().to_string(),
            },
        )
        .await;
        return Err(AppError::unauthorized(
            "AUTH_INVALID_CREDENTIALS",
            "Username or password is incorrect.",
        ));
    }

    // Reset throttling counters
    sqlx::query("UPDATE users SET failed_login_attempts = 0, locked_until = NULL WHERE id = ?")
        .bind(&uid)
        .execute(&pool)
        .await?;

    let raw_token = generate_opaque_token();
    let token_hash = sha256_hex(&raw_token);
    let csrf_token = generate_opaque_token();
    let session_id = Uuid::new_v4().to_string();
    let expires_at = (Utc::now() + Duration::hours(12)).to_rfc3339();
    let active_branch = match def_branch {
        Some(b) => b,
        None => sqlx::query_scalar::<_, String>("SELECT id FROM branches WHERE active = 1 ORDER BY is_primary DESC LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap_or_default(),
    };
    let channel = if matches!(req.channel.as_str(), "web" | "mobile" | "api") {
        req.channel.clone()
    } else {
        "web".to_string()
    };

    sqlx::query(
        "INSERT INTO sessions (id, user_id, token_hash, csrf_token, channel, device_label, active_branch_id, is_locked, created_at, last_seen_at, expires_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?)",
    )
    .bind(&session_id)
    .bind(&uid)
    .bind(&token_hash)
    .bind(&csrf_token)
    .bind(&channel)
    .bind(&req.device_label)
    .bind(&active_branch)
    .bind(&now)
    .bind(&now)
    .bind(&expires_at)
    .execute(&pool)
    .await?;

    let fake_auth = crate::auth::AuthContext {
        session_id: session_id.clone(),
        user_id: uid.clone(),
        username: username.clone(),
        full_name: full_name.clone(),
        role: role.clone(),
        can_sign_clinical: can_sign == 1,
        is_practitioner: is_prac == 1,
        registration_number: String::new(),
        registration_council: String::new(),
        active_branch_id: active_branch.clone(),
        all_branches_access: all_b == 1,
        allowed_branch_ids: vec![],
        csrf_token: csrf_token.clone(),
        channel: channel.clone(),
        is_locked: false,
        correlation_id: Uuid::new_v4().to_string(),
    };
    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &fake_auth,
            branch_id: Some(&active_branch),
            entity_type: "session",
            entity_id: &session_id,
            linked_ids: vec![uid.clone()],
            action: "login",
            reason: &format!("Signed in via {channel}"),
            redacted_diff: json!({ "channel": channel, "device": req.device_label }),
        },
    )
    .await;

    let body = json!({
        "session_id": session_id,
        "csrf_token": csrf_token,
        "bearer_token": if channel != "web" { Value::String(raw_token.clone()) } else { Value::Null },
        "user": {
            "id": uid,
            "username": username,
            "full_name": full_name,
            "role": role,
            "can_sign_clinical": can_sign == 1,
            "is_practitioner": is_prac == 1,
            "active_branch_id": active_branch,
            "all_branches_access": all_b == 1,
        }
    });

    let mut resp = Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body.to_string()))
        .map_err(|e| AppError::internal(&e.to_string()))?;

    let cookie = format!("{SESSION_COOKIE_NAME}={raw_token}; HttpOnly; SameSite=Lax; Path=/; Max-Age=43200");
    if let Ok(hv) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(SET_COOKIE, hv);
    }
    Ok(resp)
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let pool = state.db().await;
    if let Ok(auth) = authenticate_request(&pool, &headers, false, true).await {
        let now = now_utc_rfc3339();
        let _ = sqlx::query("UPDATE sessions SET revoked_at = ? WHERE id = ?")
            .bind(&now)
            .bind(&auth.session_id)
            .execute(&pool)
            .await;
        let _ = log_audit_pool(
            &pool,
            AuditEntry {
                auth: &auth,
                branch_id: None,
                entity_type: "session",
                entity_id: &auth.session_id,
                linked_ids: vec![],
                action: "logout",
                reason: "User signed out",
                redacted_diff: json!({}),
            },
        )
        .await;
    }
    let mut resp = Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(r#"{"ok":true}"#))
        .map_err(|e| AppError::internal(&e.to_string()))?;
    let clear = format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0");
    if let Ok(hv) = HeaderValue::from_str(&clear) {
        resp.headers_mut().insert(SET_COOKIE, hv);
    }
    Ok(resp)
}

pub async fn me(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, true).await?;
    let (enabled_modules, entitlement_source) = get_enabled_modules(&pool, state.config.mode).await?;

    let meta: (String, String, String, String, String, String, i64, i64) = sqlx::query_as(
        "SELECT installation_id, clinic_name, tagline, logo_text, mode, default_currency, default_slot_minutes, idle_lock_minutes
         FROM installation_meta WHERE id = 1",
    )
    .fetch_one(&pool)
    .await?;

    let branches: Vec<(String, String, String, i64)> = if auth.all_branches_access {
        sqlx::query_as("SELECT id, code, name, is_primary FROM branches WHERE active = 1 ORDER BY is_primary DESC, name ASC")
            .fetch_all(&pool)
            .await?
    } else {
        sqlx::query_as(
            "SELECT b.id, b.code, b.name, b.is_primary FROM branches b
             JOIN user_branches ub ON ub.branch_id = b.id
             WHERE ub.user_id = ? AND b.active = 1 ORDER BY b.is_primary DESC, b.name ASC",
        )
        .bind(&auth.user_id)
        .fetch_all(&pool)
        .await?
    };

    Ok(Json(json!({
        "user": {
            "id": auth.user_id,
            "username": auth.username,
            "full_name": auth.full_name,
            "role": auth.role,
            "can_sign_clinical": auth.can_sign_clinical,
            "is_practitioner": auth.is_practitioner,
            "registration_number": auth.registration_number,
            "registration_council": auth.registration_council,
            "active_branch_id": auth.active_branch_id,
            "all_branches_access": auth.all_branches_access,
            "has_clinical_read": auth.has_clinical_read(),
            "has_clinical_write": auth.has_clinical_write(),
            "has_signing_rights": auth.has_signing_rights(),
            "has_billing_write": auth.has_billing_write(),
            "has_setup_write": auth.has_setup_write(),
            "has_audit_read": auth.has_audit_read(),
            "has_buyer_access": auth.has_buyer_access(),
            "has_vendor_access": auth.has_vendor_access(),
        },
        "csrf_token": auth.csrf_token,
        "is_locked": auth.is_locked,
        "enabled_modules": enabled_modules,
        "entitlement_source": entitlement_source,
        "app_mode": state.config.mode.as_str(),
        "presenter_switch_allowed": state.config.mode.is_demo(),
        "clinic": {
            "installation_id": meta.0,
            "clinic_name": meta.1,
            "tagline": meta.2,
            "logo_text": meta.3,
            "mode": meta.4,
            "currency": meta.5,
            "default_slot_minutes": meta.6,
            "idle_lock_minutes": meta.7,
        },
        "branches": branches.into_iter().map(|(id, code, name, is_p)| json!({
            "id": id, "code": code, "name": name, "is_primary": is_p == 1
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct SwitchBranchReq {
    pub branch_id: String,
}

pub async fn switch_branch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SwitchBranchReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_branch(&pool, &req.branch_id, "POST /api/v1/auth/switch-branch").await?;
    sqlx::query("UPDATE sessions SET active_branch_id = ? WHERE id = ?")
        .bind(&req.branch_id)
        .bind(&auth.session_id)
        .execute(&pool)
        .await?;
    Ok(Json(json!({ "ok": true, "active_branch_id": req.branch_id })))
}

pub async fn lock_session(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, true).await?;
    sqlx::query("UPDATE sessions SET is_locked = 1 WHERE id = ?")
        .bind(&auth.session_id)
        .execute(&pool)
        .await?;
    Ok(Json(json!({ "locked": true })))
}

#[derive(Deserialize)]
pub struct UnlockReq {
    pub password: String,
}

pub async fn unlock_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UnlockReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, true).await?;
    let pw_hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
        .bind(&auth.user_id)
        .fetch_one(&pool)
        .await?;
    if !verify_password(&req.password, &pw_hash) {
        return Err(AppError::unauthorized("AUTH_INVALID_CREDENTIALS", "Incorrect password."));
    }
    sqlx::query("UPDATE sessions SET is_locked = 0 WHERE id = ?")
        .bind(&auth.session_id)
        .execute(&pool)
        .await?;
    Ok(Json(json!({ "locked": false })))
}

pub async fn list_sessions(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    let rows: Vec<(String, String, String, String, String, String, Option<String>)> = if auth.has_audit_read() {
        sqlx::query_as(
            "SELECT s.id, u.full_name, s.channel, s.device_label, s.created_at, s.last_seen_at, s.revoked_at
             FROM sessions s JOIN users u ON u.id = s.user_id ORDER BY s.last_seen_at DESC LIMIT 50",
        )
        .fetch_all(&pool)
        .await?
    } else {
        sqlx::query_as(
            "SELECT s.id, u.full_name, s.channel, s.device_label, s.created_at, s.last_seen_at, s.revoked_at
             FROM sessions s JOIN users u ON u.id = s.user_id WHERE s.user_id = ? ORDER BY s.last_seen_at DESC LIMIT 20",
        )
        .bind(&auth.user_id)
        .fetch_all(&pool)
        .await?
    };
    Ok(Json(json!({
        "sessions": rows.into_iter().map(|(id, name, ch, dev, ca, ls, rev)| json!({
            "id": id, "user_name": name, "channel": ch, "device_label": dev,
            "created_at": ca, "last_seen_at": ls, "revoked_at": rev, "is_current": id == auth.session_id
        })).collect::<Vec<_>>()
    })))
}

pub async fn revoke_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    let owner_id: String = sqlx::query_scalar("SELECT user_id FROM sessions WHERE id = ?")
        .bind(&id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| AppError::not_found("Session"))?;
    if owner_id != auth.user_id && !auth.has_setup_write() {
        return Err(AppError::forbidden("PERMISSION_DENIED", "You can only revoke your own sessions."));
    }
    sqlx::query("UPDATE sessions SET revoked_at = ? WHERE id = ?")
        .bind(now_utc_rfc3339())
        .bind(&id)
        .execute(&pool)
        .await?;
    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "session",
            entity_id: &id,
            linked_ids: vec![owner_id],
            action: "revoke_session",
            reason: "Session revoked by user/admin",
            redacted_diff: json!({}),
        },
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}
