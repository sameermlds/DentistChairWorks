use crate::audit::{log_audit_pool, log_audit_tx, AuditEntry};
use crate::auth::authenticate_request;
use crate::db::series::next_document_number;
use crate::domain::dates::{financial_year_from_iso, now_utc_rfc3339, today_ist_str};
use crate::errors::{ApiResult, AppError};
use crate::licensing::{
    demo_signing_key, get_enabled_modules, module_catalogue, sign_license_with_key,
    validate_module_dependencies, verify_license_envelope, LicensePayload, SignedLicenseEnvelope,
};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

pub async fn get_modules_overview(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    let (enabled, source) = get_enabled_modules(&pool, state.config.mode).await?;

    let inst_id: String = sqlx::query_scalar("SELECT installation_id FROM installation_meta WHERE id = 1")
        .fetch_one(&pool)
        .await?;

    let licenses: Vec<(String, i64, String, String, String, Option<String>, String, i64, String)> = sqlx::query_as(
        "SELECT id, revision, module_keys_json, issued_to, issued_at, expires_at, key_id, is_demo_key, imported_at
         FROM license_manifests ORDER BY revision DESC LIMIT 20",
    )
    .fetch_all(&pool)
    .await?;

    let crs: Vec<(String, String, String, String, Option<String>, String, String, String, String, String, i64, i64, String, String, String)> = sqlx::query_as(
        "SELECT c.id, c.cr_number, c.client_name, c.request_kind, c.module_key, c.title,
                c.business_reason, c.acceptance_criteria, c.status, c.quote_items_json,
                c.quote_one_time_paise, c.quote_recurring_paise, c.quote_notes, c.created_at, u.full_name
         FROM change_requests c JOIN users u ON u.id = c.requester_id ORDER BY c.created_at DESC LIMIT 50",
    )
    .fetch_all(&pool)
    .await?;

    let can_see_catalogue = auth.has_buyer_access() || auth.has_vendor_access() || state.config.mode.is_demo();

    Ok(Json(json!({
        "installation_id": inst_id,
        "app_mode": state.config.mode.as_str(),
        "presenter_switch_allowed": state.config.mode.is_demo(),
        "entitlement_source": source,
        "enabled_modules": enabled,
        "catalogue_visible": can_see_catalogue,
        "catalogue": if can_see_catalogue {
            module_catalogue().into_iter().map(|m| json!({
                "key": m.key, "name": m.name, "tier": m.tier, "catalog_version": m.catalog_version,
                "summary": m.summary, "dependencies": m.dependencies, "capabilities": m.capabilities,
                "routes": m.routes, "reports": m.reports,
                "demo_one_time_paise": m.demo_one_time_paise,
                "demo_monthly_paise": m.demo_monthly_paise,
                "is_core": m.is_core,
                "enabled": enabled.iter().any(|k| k == m.key),
            })).collect::<Vec<_>>()
        } else {
            vec![]
        },
        "bundles": [
            { "name": "Core Clinic", "modules": ["core"], "note": "All safe day-to-day clinic operations, billing, notes, consent & backups" },
            { "name": "Growth Clinic", "modules": ["core", "laboratory", "recall_crm", "practice_analytics"], "note": "Adds lab tracking, consented recall previews & analytics" },
            { "name": "All Modules Demo", "modules": ["core", "laboratory", "recall_crm", "perio_charting", "orthodontics", "consumables_sterilization", "multi_clinic", "practice_analytics", "patient_feedback"], "note": "Full suite demonstration with editable illustrative INR pricing" },
        ],
        "licenses": licenses.into_iter().map(|l| json!({
            "id": l.0, "revision": l.1,
            "module_keys": serde_json::from_str::<Vec<String>>(&l.2).unwrap_or_default(),
            "issued_to": l.3, "issued_at": l.4, "expires_at": l.5,
            "key_id": l.6, "is_demo_key": l.7 == 1, "imported_at": l.8
        })).collect::<Vec<_>>(),
        "change_requests": crs.into_iter().map(|c| json!({
            "id": c.0, "cr_number": c.1, "client_name": c.2, "request_kind": c.3,
            "module_key": c.4, "title": c.5, "business_reason": c.6, "acceptance_criteria": c.7,
            "status": c.8, "quote_items": serde_json::from_str::<Value>(&c.9).unwrap_or(json!([])),
            "quote_one_time_paise": c.10, "quote_recurring_paise": c.11, "quote_notes": c.12,
            "created_at": c.13, "requester_name": c.14
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct PresenterSwitchReq {
    /// None resets to active license manifest; Some(list) previews custom bundle in DEMO MODE ONLY.
    pub module_keys: Option<Vec<String>>,
}

pub async fn presenter_switch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PresenterSwitchReq>,
) -> ApiResult<Json<Value>> {
    if !state.config.mode.is_demo() {
        return Err(AppError::forbidden(
            "PERMISSION_DENIED",
            "Presenter bundle switch is permanently disabled in customer installations.",
        ));
    }
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "buyer", "vendor"], "POST /api/v1/modules/presenter-switch").await?;

    let val_opt = match req.module_keys {
        None => None,
        Some(keys) => {
            let norm = validate_module_dependencies(&keys)
                .map_err(|e| AppError::validation("module_keys", e))?;
            Some(serde_json::to_string(&norm).unwrap_or_default())
        }
    };
    sqlx::query("UPDATE installation_meta SET presenter_bundle_override = ?, updated_at = ? WHERE id = 1")
        .bind(&val_opt)
        .bind(now_utc_rfc3339())
        .execute(&pool)
        .await?;
    let (enabled, source) = get_enabled_modules(&pool, state.config.mode).await?;
    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "presenter_switch",
            entity_id: "installation",
            linked_ids: vec![],
            action: "preview_bundle",
            reason: "Demo presenter toggled bundle preview",
            redacted_diff: json!({ "enabled_modules": enabled, "source": source }),
        },
    )
    .await;
    Ok(Json(json!({ "ok": true, "enabled_modules": enabled, "source": source })))
}

#[derive(Deserialize)]
pub struct CreateCrReq {
    pub request_kind: String, // module_addon, bundle_upgrade, custom_feature
    pub module_key: Option<String>,
    pub title: String,
    pub business_reason: String,
    pub acceptance_criteria: String,
}

pub async fn create_change_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateCrReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["buyer", "clinic_owner"], "POST /api/v1/modules/change-requests").await?;
    if req.title.trim().is_empty() || req.business_reason.trim().is_empty() {
        return Err(AppError::validation("title", "Provide a title and business reason."));
    }
    let clinic_name: String = sqlx::query_scalar("SELECT clinic_name FROM installation_meta WHERE id = 1").fetch_one(&pool).await?;
    let branch_code: String = sqlx::query_scalar("SELECT code FROM branches WHERE id = ?").bind(&auth.active_branch_id).fetch_one(&pool).await?;
    let fy = financial_year_from_iso(&today_ist_str());
    let now = now_utc_rfc3339();
    let id = Uuid::new_v4().to_string();
    let mut tx = pool.begin().await?;
    let cr_num = next_document_number(&mut tx, &auth.active_branch_id, &branch_code, &fy, "cr").await?;
    sqlx::query(
        "INSERT INTO change_requests (id, cr_number, client_name, requester_id, request_kind, module_key, title, business_reason, acceptance_criteria, status, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'submitted', ?, ?)",
    )
    .bind(&id).bind(&cr_num).bind(&clinic_name).bind(&auth.user_id).bind(&req.request_kind)
    .bind(&req.module_key).bind(req.title.trim()).bind(req.business_reason.trim()).bind(req.acceptance_criteria.trim())
    .bind(&now).bind(&now)
    .execute(&mut *tx).await?;
    sqlx::query("INSERT INTO change_request_events (id, cr_id, action, from_status, to_status, note, actor_id, created_at) VALUES (?, ?, 'submitted', NULL, 'submitted', 'Change request raised by buyer', ?, ?)")
        .bind(Uuid::new_v4().to_string()).bind(&id).bind(&auth.user_id).bind(&now).execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "change_request",
        entity_id: &id,
        linked_ids: vec![],
        action: "create_cr",
        reason: "Buyer submitted change request",
        redacted_diff: json!({ "cr_number": cr_num, "kind": req.request_kind, "module_key": req.module_key }),
    }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "cr_number": cr_num, "status": "submitted" }))))
}

#[derive(Deserialize)]
pub struct UpdateCrStatusReq {
    pub action: String, // quote, approve, reject, mark_provisioning, mark_delivered
    #[serde(default)]
    pub quote_one_time_paise: i64,
    #[serde(default)]
    pub quote_recurring_paise: i64,
    #[serde(default)]
    pub quote_notes: String,
    #[serde(default)]
    pub note: String,
}

/// Strictly separates buyer approval from vendor provisioning. Approval NEVER enables modules by itself!
pub async fn update_cr_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<UpdateCrStatusReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    let cur: (String, Option<String>) = sqlx::query_as("SELECT status, module_key FROM change_requests WHERE id = ?")
        .bind(&id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Change Request"))?;

    let (new_status, req_roles): (&str, &[&str]) = match req.action.as_str() {
        "quote" => ("quoted", &["vendor"]),
        "approve" => ("approved", &["buyer", "clinic_owner"]),
        "reject" => ("rejected", &["buyer", "clinic_owner", "vendor"]),
        "mark_provisioning" => ("provisioning", &["vendor"]),
        "mark_delivered" => ("delivered", &["vendor"]),
        _ => return Err(AppError::validation("action", "Invalid change request action.")),
    };
    auth.require_role(&pool, req_roles, "POST /api/v1/modules/change-requests/:id/transition").await?;

    let now = now_utc_rfc3339();
    let mut tx = pool.begin().await?;
    if req.action == "quote" {
        let items = json!([
            { "description": "One-time activation / engineering (Demo illustrative)", "basis": "one_time", "amount_paise": req.quote_one_time_paise },
            { "description": "Monthly recurring subscription (Demo illustrative)", "basis": "recurring", "amount_paise": req.quote_recurring_paise }
        ]);
        sqlx::query("UPDATE change_requests SET status='quoted', quote_items_json=?, quote_one_time_paise=?, quote_recurring_paise=?, quote_notes=?, updated_at=? WHERE id=?")
            .bind(items.to_string()).bind(req.quote_one_time_paise).bind(req.quote_recurring_paise).bind(&req.quote_notes).bind(&now).bind(&id)
            .execute(&mut *tx).await?;
    } else if req.action == "approve" {
        sqlx::query("UPDATE change_requests SET status='approved', approved_by=?, approved_at=?, updated_at=? WHERE id=?")
            .bind(&auth.user_id).bind(&now).bind(&now).bind(&id).execute(&mut *tx).await?;
    } else {
        sqlx::query("UPDATE change_requests SET status=?, updated_at=? WHERE id=?")
            .bind(new_status).bind(&now).bind(&id).execute(&mut *tx).await?;
    }
    sqlx::query("INSERT INTO change_request_events (id, cr_id, action, from_status, to_status, note, actor_id, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(Uuid::new_v4().to_string()).bind(&id).bind(&req.action).bind(&cur.0).bind(new_status).bind(&req.note).bind(&auth.user_id).bind(&now)
        .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "change_request",
        entity_id: &id,
        linked_ids: vec![],
        action: &format!("cr_{}", req.action),
        reason: if req.note.is_empty() { "Change request transition" } else { &req.note },
        redacted_diff: json!({ "from": cur.0, "to": new_status, "note": "Approval alone does not activate features; import a signed license manifest." }),
    }).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "status": new_status, "note": "Features are enabled only by importing a valid signed license manifest." })))
}

#[derive(Deserialize)]
pub struct GenerateDemoLicenseReq {
    pub module_keys: Vec<String>,
    pub expires_at: Option<String>,
}

/// DEMO MODE ONLY: simulates the offline vendor signing tool using the labelled demo test key.
pub async fn generate_demo_license(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<GenerateDemoLicenseReq>,
) -> ApiResult<Json<Value>> {
    if !state.config.mode.is_demo() {
        return Err(AppError::forbidden("LICENSE_INVALID", "Demo license generation is permanently disabled in customer mode."));
    }
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["vendor"], "POST /api/v1/modules/license/demo-sign").await?;
    let norm = validate_module_dependencies(&req.module_keys).map_err(|e| AppError::validation("module_keys", e))?;
    let (inst_id, clinic_name): (String, String) = sqlx::query_as("SELECT installation_id, clinic_name FROM installation_meta WHERE id = 1")
        .fetch_one(&pool).await?;
    let max_rev: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(revision), 0) FROM license_manifests").fetch_one(&pool).await.unwrap_or(0);
    let payload = LicensePayload {
        installation_id: inst_id,
        product: "chairbook".into(),
        revision: max_rev + 1,
        module_keys: norm,
        issued_to: format!("{clinic_name} (Demo Manifest)"),
        issued_at: now_utc_rfc3339(),
        expires_at: req.expires_at,
        key_id: "demo-test-key-v1".into(),
        is_demo_key: true,
    };
    let env = sign_license_with_key(&payload, &demo_signing_key());
    Ok(Json(json!({ "envelope": env, "warning": "Signed with DEMO TEST KEY only. Customer installations reject demo keys." })))
}

#[derive(Deserialize)]
pub struct ImportLicenseReq {
    pub envelope: SignedLicenseEnvelope,
}

pub async fn import_license(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ImportLicenseReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["buyer", "clinic_owner", "admin_only"], "POST /api/v1/modules/license/import").await?;

    let inst_id: String = sqlx::query_scalar("SELECT installation_id FROM installation_meta WHERE id = 1").fetch_one(&pool).await?;
    let max_rev: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(revision), 0) FROM license_manifests").fetch_one(&pool).await.unwrap_or(0);
    let today = today_ist_str();

    verify_license_envelope(
        &req.envelope,
        &inst_id,
        max_rev,
        state.config.mode,
        state.config.vendor_public_key_b64.as_deref(),
        &today,
    )
    .map_err(|e| AppError::new(StatusCode::BAD_REQUEST, "LICENSE_INVALID", e))?;

    let p = &req.envelope.payload;
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE license_manifests SET active = 0").execute(&mut *tx).await?;
    sqlx::query(
        "INSERT INTO license_manifests (id, installation_id, product, revision, module_keys_json, issued_to, issued_at, expires_at, key_id, is_demo_key, raw_manifest_json, signature_b64, imported_by, imported_at, active)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1)",
    )
    .bind(&id).bind(&p.installation_id).bind(&p.product).bind(p.revision)
    .bind(serde_json::to_string(&p.module_keys).unwrap_or_default()).bind(&p.issued_to)
    .bind(&p.issued_at).bind(&p.expires_at).bind(&p.key_id).bind(if p.is_demo_key { 1 } else { 0 })
    .bind(serde_json::to_string(&req.envelope).unwrap_or_default()).bind(&req.envelope.signature_b64)
    .bind(&auth.user_id).bind(&now)
    .execute(&mut *tx).await?;
    // Clear presenter override when a fresh license is imported so presenter immediately sees the new entitlement!
    sqlx::query("UPDATE installation_meta SET presenter_bundle_override = NULL, updated_at = ? WHERE id = 1")
        .bind(&now).execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "license_manifest",
        entity_id: &id,
        linked_ids: vec![],
        action: "import_license",
        reason: "Imported verified signed license manifest",
        redacted_diff: json!({ "revision": p.revision, "module_keys": p.module_keys, "is_demo_key": p.is_demo_key }),
    }).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "revision": p.revision, "module_keys": p.module_keys })))
}
