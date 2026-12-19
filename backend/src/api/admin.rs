//! Audit log, security denials, encrypted backup/transfer wizard, open JSON export,
//! guarded demo reset, mobile sync change feed, error catalogue & OpenAPI spec.

use crate::audit::{log_audit_pool, AuditEntry};
use crate::auth::authenticate_request;
use crate::backup::{compute_reconciliation, create_encrypted_backup, export_open_json, verify_archive_in_staging};
use crate::errors::{error_catalogue, ApiResult, AppError};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;

pub async fn get_error_catalogue() -> Json<Value> {
    Json(json!({ "errors": error_catalogue() }))
}

pub async fn health(State(state): State<AppState>) -> Json<Value> {
    let pool = state.db().await;
    let schema = crate::db::current_schema_version(&pool).await;
    Json(json!({
        "status": "ok",
        "product": "chairbook",
        "version": env!("CARGO_PKG_VERSION"),
        "mode": state.config.mode.as_str(),
        "schema_version": schema,
    }))
}

#[derive(Deserialize)]
pub struct AuditQuery {
    #[serde(default)]
    pub entity_type: String,
    #[serde(default)]
    pub q: String,
}

pub async fn list_audit_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<AuditQuery>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    auth.require_role(&pool, &["clinic_owner", "auditor", "admin_only"], "GET /api/v1/admin/audit").await?;

    let pat = format!("%{}%", q.q.trim());
    let rows: Vec<(String, String, String, String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, actor_name, actor_role, entity_type, entity_id, action, reason, redacted_diff_json, correlation_id, created_at
         FROM audit_events
         WHERE (? = '' OR entity_type = ?) AND (action LIKE ? OR reason LIKE ? OR actor_name LIKE ? OR entity_id LIKE ?)
         ORDER BY created_at DESC LIMIT 150",
    )
    .bind(q.entity_type.trim())
    .bind(q.entity_type.trim())
    .bind(&pat).bind(&pat).bind(&pat).bind(&pat)
    .fetch_all(&pool)
    .await?;

    let denials: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, actor_role, endpoint, error_code, safe_reason, correlation_id, created_at
         FROM security_denials ORDER BY created_at DESC LIMIT 60",
    )
    .fetch_all(&pool)
    .await?;

    Ok(Json(json!({
        "events": rows.into_iter().map(|r| json!({
            "id": r.0, "actor_name": r.1, "actor_role": r.2, "entity_type": r.3,
            "entity_id": r.4, "action": r.5, "reason": r.6,
            "redacted_diff": serde_json::from_str::<Value>(&r.7).unwrap_or(json!({})),
            "correlation_id": r.8, "created_at": r.9
        })).collect::<Vec<_>>(),
        "security_denials": denials.into_iter().map(|d| json!({
            "id": d.0, "actor_role": d.1, "endpoint": d.2, "error_code": d.3,
            "safe_reason": d.4, "correlation_id": d.5, "created_at": d.6
        })).collect::<Vec<_>>(),
    })))
}

pub async fn list_backups(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only", "auditor"], "GET /api/v1/admin/backups").await?;

    let rows: Vec<(String, String, i64, String, i64, String, String, String)> = sqlx::query_as(
        "SELECT id, filename, size_bytes, sha256_hash, schema_version, reconciliation_json, status, created_at
         FROM backup_records ORDER BY created_at DESC LIMIT 30",
    )
    .fetch_all(&pool)
    .await?;
    let recon = compute_reconciliation(&pool, &state.config.attachments_dir).await?;
    Ok(Json(json!({
        "current_reconciliation": recon,
        "backups": rows.into_iter().map(|r| json!({
            "id": r.0, "filename": r.1, "size_bytes": r.2, "sha256_hash": r.3,
            "schema_version": r.4, "reconciliation": serde_json::from_str::<Value>(&r.5).unwrap_or(json!({})),
            "status": r.6, "created_at": r.7
        })).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
pub struct CreateBackupReq {
    pub passphrase: String,
}

pub async fn create_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateBackupReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/admin/backups").await?;
    let (id, path, manifest, hash, size) = create_encrypted_backup(
        &pool,
        &state.config.attachments_dir,
        &state.config.backups_dir,
        &req.passphrase,
        &auth.user_id,
    )
    .await?;
    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "backup",
            entity_id: &id,
            linked_ids: vec![],
            action: "create_encrypted_backup",
            reason: "Consistent online SQLite backup + attachments encrypted with AES-256-GCM",
            redacted_diff: json!({ "size_bytes": size, "sha256_hash": hash, "schema_version": manifest.schema_version }),
        },
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "filename": path.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            "size_bytes": size,
            "sha256_hash": hash,
            "manifest": manifest,
        })),
    ))
}

#[derive(Deserialize)]
pub struct VerifyBackupReq {
    pub filename: String,
    pub passphrase: String,
}

pub async fn verify_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<VerifyBackupReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/admin/backups/verify").await?;
    if req.filename.contains("..") || req.filename.contains('/') || req.filename.contains('\\') {
        return Err(AppError::validation("filename", "Invalid backup filename."));
    }
    let path = state.config.backups_dir.join(&req.filename);
    let bytes = fs::read(&path).map_err(|_| AppError::not_found("Backup file"))?;
    let staging = state.config.backups_dir.join("_verify_staging");
    let manifest = verify_archive_in_staging(&bytes, &req.passphrase, &staging).await?;
    let _ = fs::remove_dir_all(&staging);
    Ok(Json(json!({ "ok": true, "verified_in_staging": true, "manifest": manifest })))
}

pub async fn open_json_export(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only", "auditor"], "GET /api/v1/admin/export-json").await?;
    let data = export_open_json(&pool).await?;
    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "export",
            entity_id: "open_json",
            linked_ids: vec![],
            action: "export_open_json",
            reason: "Open JSON migration package summary exported",
            redacted_diff: json!({}),
        },
    )
    .await;
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/json")
        .header(CONTENT_DISPOSITION, "attachment; filename=\"chairbook_open_export.json\"")
        .body(axum::body::Body::from(serde_json::to_string_pretty(&data).unwrap_or_default()))
        .map_err(|e| AppError::internal(&e.to_string()))
}

pub async fn download_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(filename): Path<String>,
) -> ApiResult<Response> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "GET /api/v1/admin/backups/:filename/download").await?;
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err(AppError::validation("filename", "Invalid filename."));
    }
    let bytes = fs::read(state.config.backups_dir.join(&filename)).map_err(|_| AppError::not_found("Backup file"))?;
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/octet-stream")
        .header(CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}\""))
        .body(axum::body::Body::from(bytes))
        .map_err(|e| AppError::internal(&e.to_string()))
}

/// Scoped mobile sync change feed for the future Android client.
/// Uses monotonic cursor and NEVER leaks clinical details to non-clinical roles!
#[derive(Deserialize)]
pub struct SyncQuery {
    #[serde(default)]
    pub cursor: i64,
    #[serde(default = "default_sync_limit")]
    pub limit: i64,
}
fn default_sync_limit() -> i64 { 100 }

pub async fn sync_changes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<SyncQuery>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    let can_clinical = auth.has_clinical_read();
    let limit = q.limit.clamp(1, 500);
    let rows: Vec<(i64, String, String, String, i64, String, String, String)> = sqlx::query_as(
        "SELECT cursor, entity_type, entity_id, op, version, sensitivity, payload_json, changed_at
         FROM sync_changes
         WHERE branch_id = ? AND cursor > ? AND (? = 1 OR sensitivity <> 'clinical')
         ORDER BY cursor ASC LIMIT ?",
    )
    .bind(&auth.active_branch_id)
    .bind(q.cursor)
    .bind(if can_clinical { 1 } else { 0 })
    .bind(limit)
    .fetch_all(&pool)
    .await?;
    let next_cursor = rows.last().map(|r| r.0).unwrap_or(q.cursor);
    Ok(Json(json!({
        "branch_id": auth.active_branch_id,
        "cursor": q.cursor,
        "next_cursor": next_cursor,
        "clinical_included": can_clinical,
        "changes": rows.into_iter().map(|r| json!({
            "cursor": r.0, "entity_type": r.1, "entity_id": r.2, "op": r.3,
            "version": r.4, "sensitivity": r.5,
            "payload": serde_json::from_str::<Value>(&r.6).unwrap_or(json!({})),
            "changed_at": r.7
        })).collect::<Vec<_>>()
    })))
}

pub async fn reset_demo_endpoint(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    if !state.config.mode.is_demo() {
        return Err(AppError::forbidden("PERMISSION_DENIED", "Demo reset is permanently disabled in customer installations."));
    }
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner"], "POST /api/v1/admin/reset-demo").await?;

    // Clear override back to All Modules Demo
    sqlx::query("UPDATE installation_meta SET presenter_bundle_override = NULL WHERE id = 1")
        .execute(&pool)
        .await?;
    Ok(Json(json!({ "ok": true, "message": "Presenter bundle reset to All Modules Demo. For full database reset restart with --reset-demo." })))
}

pub async fn openapi_json() -> Json<Value> {
    Json(json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Chairbook Dental Clinic CRM & Mini EMR API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Single Rust modular monolith API for web and future Android clients. Auth via HttpOnly session cookie + X-CSRF-Token (web) or Bearer opaque token (mobile)."
        },
        "servers": [{ "url": "/api/v1" }],
        "components": {
            "securitySchemes": {
                "bearerAuth": { "type": "http", "scheme": "bearer" },
                "cookieAuth": { "type": "apiKey", "in": "cookie", "name": "chairbook_session" }
            },
            "parameters": {
                "IdempotencyKey": { "name": "Idempotency-Key", "in": "header", "required": false, "schema": { "type": "string" } }
            }
        },
        "paths": {
            "/health": { "get": { "summary": "Server health & schema version" } },
            "/meta/errors": { "get": { "summary": "Central shared error catalogue" } },
            "/auth/login": { "post": { "summary": "Authenticate web or mobile session" } },
            "/auth/me": { "get": { "summary": "Current user, permissions, clinic & enabled modules" } },
            "/appointments/schedule": { "get": { "summary": "Operational day schedule grid & waitlist (no clinical text)" } },
            "/appointments": { "post": { "summary": "Book appointment with transactional overlap check & idempotency" } },
            "/appointments/{id}/move": { "patch": { "summary": "Reschedule with optimistic version check" } },
            "/appointments/{id}/status": { "patch": { "summary": "Arrive / seat / check out / cancel / no-show" } },
            "/appointments/waiting-display": { "get": { "summary": "Privacy-safe waiting display (tokens + initials only)" } },
            "/patients": { "get": { "summary": "Search patients" }, "post": { "summary": "Register patient (shared phone allowed)" } },
            "/patients/{id}": { "get": { "summary": "Patient summary, family links & privacy requests" } },
            "/patients/merge": { "post": { "summary": "Reviewed duplicate merge preserving identifiers" } },
            "/clinical/patients/{id}/chart": { "get": { "summary": "Medical history, FDI odontogram findings & notes (clinical roles only)" } },
            "/clinical/patients/{id}/findings": { "post": { "summary": "Save clinician-entered tooth finding" } },
            "/clinical/patients/{id}/notes": { "post": { "summary": "Create draft or signed clinical note" } },
            "/clinical/notes/{id}/addendum": { "post": { "summary": "Append linked signed addendum (original immutable)" } },
            "/treatment/patients/{id}/plans": { "get": { "summary": "List versioned treatment plans" }, "post": { "summary": "Create itemized estimate" } },
            "/treatment/plans/{id}/consent": { "post": { "summary": "Capture informed consent for exact plan version" } },
            "/documents/{id}/download": { "get": { "summary": "Authorized download of protected attachment (denied & logged for reception)" } },
            "/billing/overview": { "get": { "summary": "Invoices, receipts, unbilled stages & daily closings" } },
            "/billing/invoices": { "post": { "summary": "Issue GST/exempt invoice with idempotency & duplicate-billing guard" } },
            "/billing/receipts": { "post": { "summary": "Record advance or invoice payment receipt" } },
            "/billing/advances/allocate": { "post": { "summary": "Allocate advance without double-counting collections" } },
            "/billing/credit-notes": { "post": { "summary": "Issue linked credit note" } },
            "/billing/daily-closing": { "post": { "summary": "Close day cash/UPI/card totals" } },
            "/reports": { "get": { "summary": "Reports & formula-safe CSV export" } },
            "/trace/{entity_type}/{entity_id}": { "get": { "summary": "Bidirectional Trace graph with field-level privacy" } },
            "/modules/overview": { "get": { "summary": "Module catalogue, bundles, licenses & CRs" } },
            "/modules/presenter-switch": { "post": { "summary": "Demo-only bundle preview toggle" } },
            "/modules/change-requests": { "post": { "summary": "Buyer submits CR" } },
            "/modules/license/import": { "post": { "summary": "Import Ed25519 signed license manifest" } },
            "/lab/cases": { "get": { "summary": "Dental lab cases & margins (requires laboratory module)" }, "post": { "summary": "Open lab case" } },
            "/recalls": { "get": { "summary": "Consented recall previews (requires recall_crm module)" } },
            "/perio/patients/{id}": { "get": { "summary": "6-site perio charts (requires perio_charting)" } },
            "/ortho/patients/{id}": { "get": { "summary": "Orthodontic stages (requires orthodontics)" } },
            "/consumables": { "get": { "summary": "Batches, expiry & sterilization cycles (requires consumables_sterilization)" } },
            "/consumables/cycles/{id}/release": { "post": { "summary": "Blocks release of failed BI/CI cycle" } },
            "/feedback": { "get": { "summary": "Tested example extension module" } },
            "/sync/changes": { "get": { "summary": "Scoped mobile change feed with monotonic cursor" } },
            "/admin/audit": { "get": { "summary": "Append-only audit trail & security denials" } },
            "/admin/backups": { "get": { "summary": "Backup history & dental reconciliation" }, "post": { "summary": "Create AES-256-GCM encrypted portable backup" } }
        }
    }))
}
