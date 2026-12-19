use crate::audit::{log_audit_pool, AuditEntry};
use crate::auth::{authenticate_request, hash_password};
use crate::domain::csv::build_csv;
use crate::domain::dates::now_utc_rfc3339;
use crate::errors::{ApiResult, AppError};
use crate::licensing::require_module_enabled;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

pub async fn get_clinic_profile(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let _auth = authenticate_request(&pool, &headers, false, false).await?;
    #[derive(sqlx::FromRow)]
    struct ClinicRow {
        installation_id: String, clinic_name: String, legal_name: String, tagline: String, logo_text: String,
        phone: String, email: String, website: String, gstin: String, pan: String,
        stationery_header: String, stationery_footer: String, privacy_notice: String,
        default_slot_minutes: i64, idle_lock_minutes: i64, version: i64,
        last_backup_at: Option<String>, last_backup_status: Option<String>,
    }
    let row: ClinicRow = sqlx::query_as(
        "SELECT installation_id, clinic_name, legal_name, tagline, logo_text, phone, email, website, gstin, pan,
                stationery_header, stationery_footer, privacy_notice, default_slot_minutes, idle_lock_minutes, version, last_backup_at, last_backup_status
         FROM installation_meta WHERE id = 1",
    )
    .fetch_one(&pool)
    .await?;
    Ok(Json(json!({
        "installation_id": row.installation_id,
        "clinic_name": row.clinic_name,
        "legal_name": row.legal_name,
        "tagline": row.tagline,
        "logo_text": row.logo_text,
        "phone": row.phone,
        "email": row.email,
        "website": row.website,
        "gstin": row.gstin,
        "pan": row.pan,
        "stationery_header": row.stationery_header,
        "stationery_footer": row.stationery_footer,
        "privacy_notice": row.privacy_notice,
        "default_slot_minutes": row.default_slot_minutes,
        "idle_lock_minutes": row.idle_lock_minutes,
        "version": row.version,
        "last_backup_at": row.last_backup_at,
        "last_backup_status": row.last_backup_status,
    })))
}

#[derive(Deserialize)]
pub struct UpdateClinicReq {
    pub clinic_name: String,
    pub legal_name: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub logo_text: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub website: String,
    #[serde(default)]
    pub gstin: String,
    #[serde(default)]
    pub pan: String,
    #[serde(default)]
    pub stationery_header: String,
    #[serde(default)]
    pub stationery_footer: String,
    #[serde(default)]
    pub privacy_notice: String,
    #[serde(default = "default_slot")]
    pub default_slot_minutes: i64,
    #[serde(default = "default_idle")]
    pub idle_lock_minutes: i64,
    pub version: i64,
}
fn default_slot() -> i64 { 30 }
fn default_idle() -> i64 { 15 }

pub async fn update_clinic_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdateClinicReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "PUT /api/v1/setup/clinic").await?;
    if req.clinic_name.trim().is_empty() {
        return Err(AppError::validation("clinic_name", "Clinic name is required."));
    }
    let now = now_utc_rfc3339();
    let res = sqlx::query(
        "UPDATE installation_meta SET clinic_name=?, legal_name=?, tagline=?, logo_text=?, phone=?, email=?, website=?,
         gstin=?, pan=?, stationery_header=?, stationery_footer=?, privacy_notice=?, default_slot_minutes=?, idle_lock_minutes=?,
         version = version + 1, updated_at=? WHERE id = 1 AND version = ?",
    )
    .bind(req.clinic_name.trim())
    .bind(req.legal_name.trim())
    .bind(&req.tagline)
    .bind(&req.logo_text)
    .bind(&req.phone)
    .bind(&req.email)
    .bind(&req.website)
    .bind(&req.gstin)
    .bind(&req.pan)
    .bind(&req.stationery_header)
    .bind(&req.stationery_footer)
    .bind(&req.privacy_notice)
    .bind(req.default_slot_minutes.clamp(10, 120))
    .bind(req.idle_lock_minutes.clamp(1, 120))
    .bind(&now)
    .bind(req.version)
    .execute(&pool)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::conflict("STALE_VERSION", "Clinic settings were updated by another user. Refresh and compare before saving."));
    }
    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "clinic_profile",
            entity_id: "installation",
            linked_ids: vec![],
            action: "update_settings",
            reason: "Updated clinic identity and stationery",
            redacted_diff: json!({ "clinic_name": req.clinic_name }),
        },
    )
    .await;
    Ok(Json(json!({ "ok": true, "version": req.version + 1 })))
}

pub async fn get_setup_overview(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;

    let branches: Vec<(String, String, String, String, String, String, String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT id, code, name, address_line1, city, state, state_code, pin_code, phone, is_primary, active FROM branches ORDER BY is_primary DESC, name ASC",
    ).fetch_all(&pool).await?;

    let chairs: Vec<(String, String, String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT id, branch_id, code, name, description, display_order, active FROM chairs ORDER BY display_order ASC, name ASC",
    ).fetch_all(&pool).await?;

    let hours: Vec<(String, String, i64, i64, String, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT id, branch_id, day_of_week, is_open, open_time, close_time, break_start, break_end FROM clinic_hours WHERE branch_id = ? ORDER BY day_of_week ASC",
    ).bind(&auth.active_branch_id).fetch_all(&pool).await?;

    let staff: Vec<(String, String, String, String, i64, i64, String, String, String, String, i64, Option<String>, i64)> = sqlx::query_as(
        "SELECT id, username, full_name, role, can_sign_clinical, is_practitioner, registration_number, registration_council, speciality, qualification, all_branches_access, default_branch_id, active FROM users ORDER BY is_practitioner DESC, full_name ASC",
    ).fetch_all(&pool).await?;

    let procedures: Vec<(String, String, String, String, i64, i64, i64, Option<String>, i64, i64, Option<i64>)> = sqlx::query_as(
        "SELECT p.id, p.code, p.name, p.category, p.default_fee_paise, p.default_duration_minutes, p.requires_tooth,
                p.tax_profile_id, p.active, p.version, bf.fee_paise
         FROM procedures p
         LEFT JOIN branch_procedure_fees bf ON bf.procedure_id = p.id AND bf.branch_id = ?
         ORDER BY p.category ASC, p.code ASC",
    ).bind(&auth.active_branch_id).fetch_all(&pool).await?;

    let tax_profiles: Vec<(String, String, String, String, String, String, i64, i64, i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT id, code, name, supply_type, hsn_sac, tax_treatment, cgst_bps, sgst_bps, igst_bps, price_includes_tax, is_demo_illustrative, active FROM tax_profiles ORDER BY code ASC",
    ).fetch_all(&pool).await?;

    let labs: Vec<(String, String, String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT id, code, name, contact_person, phone, turnaround_days, active FROM laboratories ORDER BY name ASC",
    ).fetch_all(&pool).await?;

    let referrals: Vec<(String, String, String, String, i64)> = sqlx::query_as(
        "SELECT id, code, name, kind, active FROM referral_sources ORDER BY name ASC",
    ).fetch_all(&pool).await?;

    let consent_templates: Vec<(String, String, String, String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT id, code, title, procedure_category, version_label, body_text, requires_guardian_under_age, active FROM consent_templates ORDER BY title ASC",
    ).fetch_all(&pool).await?;

    let payment_modes: Vec<(String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT id, code, label, requires_reference, active FROM payment_modes ORDER BY code ASC",
    ).fetch_all(&pool).await?;

    let leave: Vec<(String, String, String, String, String, Option<String>, Option<String>, String)> = sqlx::query_as(
        "SELECT l.id, l.user_id, u.full_name, l.start_date, l.end_date, l.start_time, l.end_time, l.reason
         FROM staff_leave l JOIN users u ON u.id = l.user_id ORDER BY l.start_date DESC LIMIT 50",
    ).fetch_all(&pool).await?;

    let series: Vec<(String, String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT id, branch_id, financial_year, doc_type, next_number, padding FROM document_series WHERE branch_id = ? ORDER BY doc_type ASC",
    ).bind(&auth.active_branch_id).fetch_all(&pool).await?;

    Ok(Json(json!({
        "branches": branches.into_iter().map(|r| json!({
            "id": r.0, "code": r.1, "name": r.2, "address_line1": r.3, "city": r.4,
            "state": r.5, "state_code": r.6, "pin_code": r.7, "phone": r.8, "is_primary": r.9 == 1, "active": r.10 == 1
        })).collect::<Vec<_>>(),
        "chairs": chairs.into_iter().map(|r| json!({
            "id": r.0, "branch_id": r.1, "code": r.2, "name": r.3, "description": r.4, "display_order": r.5, "active": r.6 == 1
        })).collect::<Vec<_>>(),
        "clinic_hours": hours.into_iter().map(|r| json!({
            "id": r.0, "branch_id": r.1, "day_of_week": r.2, "is_open": r.3 == 1, "open_time": r.4, "close_time": r.5, "break_start": r.6, "break_end": r.7
        })).collect::<Vec<_>>(),
        "staff": staff.into_iter().map(|r| json!({
            "id": r.0, "username": r.1, "full_name": r.2, "role": r.3, "can_sign_clinical": r.4 == 1,
            "is_practitioner": r.5 == 1, "registration_number": r.6, "registration_council": r.7,
            "speciality": r.8, "qualification": r.9, "all_branches_access": r.10 == 1, "default_branch_id": r.11, "active": r.12 == 1
        })).collect::<Vec<_>>(),
        "procedures": procedures.into_iter().map(|r| json!({
            "id": r.0, "code": r.1, "name": r.2, "category": r.3,
            "default_fee_paise": r.4, "effective_fee_paise": r.10.unwrap_or(r.4),
            "default_duration_minutes": r.5, "requires_tooth": r.6 == 1, "tax_profile_id": r.7,
            "active": r.8 == 1, "version": r.9, "has_branch_override": r.10.is_some()
        })).collect::<Vec<_>>(),
        "tax_profiles": tax_profiles.into_iter().map(|r| json!({
            "id": r.0, "code": r.1, "name": r.2, "supply_type": r.3, "hsn_sac": r.4,
            "tax_treatment": r.5, "cgst_bps": r.6, "sgst_bps": r.7, "igst_bps": r.8,
            "price_includes_tax": r.9 == 1, "is_demo_illustrative": r.10 == 1, "active": r.11 == 1
        })).collect::<Vec<_>>(),
        "laboratories": labs.into_iter().map(|r| json!({
            "id": r.0, "code": r.1, "name": r.2, "contact_person": r.3, "phone": r.4, "turnaround_days": r.5, "active": r.6 == 1
        })).collect::<Vec<_>>(),
        "referral_sources": referrals.into_iter().map(|r| json!({
            "id": r.0, "code": r.1, "name": r.2, "kind": r.3, "active": r.4 == 1
        })).collect::<Vec<_>>(),
        "consent_templates": consent_templates.into_iter().map(|r| json!({
            "id": r.0, "code": r.1, "title": r.2, "procedure_category": r.3,
            "version_label": r.4, "body_text": r.5, "requires_guardian_under_age": r.6, "active": r.7 == 1
        })).collect::<Vec<_>>(),
        "payment_modes": payment_modes.into_iter().map(|r| json!({
            "id": r.0, "code": r.1, "label": r.2, "requires_reference": r.3 == 1, "active": r.4 == 1
        })).collect::<Vec<_>>(),
        "staff_leave": leave.into_iter().map(|r| json!({
            "id": r.0, "user_id": r.1, "user_name": r.2, "start_date": r.3, "end_date": r.4,
            "start_time": r.5, "end_time": r.6, "reason": r.7
        })).collect::<Vec<_>>(),
        "document_series": series.into_iter().map(|r| json!({
            "id": r.0, "branch_id": r.1, "financial_year": r.2, "doc_type": r.3, "next_number": r.4, "padding": r.5
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct CreateProcedureReq {
    pub code: String,
    pub name: String,
    pub category: String,
    pub default_fee_paise: i64,
    #[serde(default = "default_slot")]
    pub default_duration_minutes: i64,
    #[serde(default)]
    pub requires_tooth: bool,
    pub tax_profile_id: Option<String>,
}

pub async fn create_procedure(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateProcedureReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/setup/procedures").await?;

    let norm_code = req.code.trim().to_uppercase();
    if norm_code.is_empty() {
        return Err(AppError::validation("code", "Procedure code is required."));
    }
    if req.name.trim().is_empty() {
        return Err(AppError::validation("name", "Procedure name is required."));
    }
    if req.default_fee_paise < 0 {
        return Err(AppError::validation("default_fee_paise", "Fee cannot be negative."));
    }

    // Duplicate detection — offer existing record instead of blind failure!
    let existing: Option<(String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT id, code, name, default_fee_paise, active FROM procedures WHERE UPPER(code) = ?",
    )
    .bind(&norm_code)
    .fetch_optional(&pool)
    .await?;

    if let Some((eid, ecode, ename, efee, eactive)) = existing {
        return Err(AppError::conflict(
            "DUPLICATE_CODE",
            format!("Procedure code '{ecode}' already exists as '{ename}'."),
        )
        .with_field("code")
        .with_context(json!({
            "existing_id": eid,
            "existing_code": ecode,
            "existing_name": ename,
            "existing_fee_paise": efee,
            "existing_active": eactive == 1
        }))
        .with_fix("Open the existing procedure to edit it, or choose a different code. Your draft is preserved."));
    }

    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query(
        "INSERT INTO procedures (id, code, name, category, default_fee_paise, default_duration_minutes, requires_tooth, allow_multi_tooth, tax_profile_id, billable_by_default, active, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?, 1, 1, ?, ?)",
    )
    .bind(&id)
    .bind(&norm_code)
    .bind(req.name.trim())
    .bind(req.category.trim())
    .bind(req.default_fee_paise)
    .bind(req.default_duration_minutes.clamp(5, 360))
    .bind(if req.requires_tooth { 1 } else { 0 })
    .bind(&req.tax_profile_id)
    .bind(&now)
    .bind(&now)
    .execute(&pool)
    .await?;

    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "procedure",
            entity_id: &id,
            linked_ids: vec![],
            action: "create",
            reason: "Added procedure to master catalogue",
            redacted_diff: json!({ "code": norm_code, "fee_paise": req.default_fee_paise }),
        },
    )
    .await;

    Ok((StatusCode::CREATED, Json(json!({ "id": id, "code": norm_code, "name": req.name.trim() }))))
}

#[derive(Deserialize)]
pub struct ToggleActiveReq {
    pub active: bool,
}

pub async fn set_procedure_active(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<ToggleActiveReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "PATCH /api/v1/setup/procedures/:id").await?;
    let refs: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM treatment_plan_items WHERE procedure_id = ?) + (SELECT COUNT(*) FROM invoice_items WHERE procedure_id = ?)",
    )
    .bind(&id)
    .bind(&id)
    .fetch_one(&pool)
    .await
    .unwrap_or(0);
    sqlx::query("UPDATE procedures SET active = ?, version = version + 1, updated_at = ? WHERE id = ?")
        .bind(if req.active { 1 } else { 0 })
        .bind(now_utc_rfc3339())
        .bind(&id)
        .execute(&pool)
        .await?;
    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "procedure",
            entity_id: &id,
            linked_ids: vec![],
            action: if req.active { "reactivate" } else { "deactivate" },
            reason: "Updated master active state (referenced rows preserved)",
            redacted_diff: json!({ "active": req.active, "referenced_count": refs }),
        },
    )
    .await;
    Ok(Json(json!({ "ok": true, "active": req.active, "referenced_count": refs })))
}

#[derive(Deserialize)]
pub struct BranchFeeReq {
    pub branch_id: String,
    pub procedure_id: String,
    pub fee_paise: i64,
}

pub async fn set_branch_fee(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BranchFeeReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/setup/branch-fees").await?;
    require_module_enabled(&pool, state.config.mode, &auth, "multi_clinic", "POST /api/v1/setup/branch-fees").await?;
    sqlx::query(
        "INSERT INTO branch_procedure_fees (branch_id, procedure_id, fee_paise, updated_at)
         VALUES (?, ?, ?, ?)
         ON CONFLICT(branch_id, procedure_id) DO UPDATE SET fee_paise = excluded.fee_paise, updated_at = excluded.updated_at",
    )
    .bind(&req.branch_id)
    .bind(&req.procedure_id)
    .bind(req.fee_paise.max(0))
    .bind(now_utc_rfc3339())
    .execute(&pool)
    .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct CsvImportReq {
    pub csv_text: String,
    #[serde(default = "default_dry")]
    pub dry_run: bool,
    #[serde(default = "default_dup")]
    pub duplicate_policy: String, // "skip" | "error" | "update"
}
fn default_dry() -> bool { true }
fn default_dup() -> String { "error".to_string() }

pub async fn import_procedures_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CsvImportReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/setup/procedures/import-csv").await?;

    let mut rdr = csv::Reader::from_reader(req.csv_text.as_bytes());
    let mut errors: Vec<Value> = Vec::new();
    let mut preview: Vec<Value> = Vec::new();
    let mut valid_rows: Vec<(String, String, String, i64, i64, bool)> = Vec::new();

    for (idx, result) in rdr.records().enumerate() {
        let row_num = idx + 2;
        let rec = match result {
            Ok(r) => r,
            Err(e) => {
                errors.push(json!({ "row": row_num, "field": "line", "error": e.to_string() }));
                continue;
            }
        };
        let code = rec.get(0).unwrap_or("").trim().to_uppercase();
        let name = rec.get(1).unwrap_or("").trim().to_string();
        let category = rec.get(2).unwrap_or("General").trim().to_string();
        let fee_str = rec.get(3).unwrap_or("").trim();
        let dur_str = rec.get(4).unwrap_or("30").trim();
        let req_tooth = matches!(rec.get(5).unwrap_or("").trim().to_lowercase().as_str(), "true" | "1" | "yes");

        if code.is_empty() {
            errors.push(json!({ "row": row_num, "field": "code", "error": "Code is required" }));
            continue;
        }
        if name.is_empty() {
            errors.push(json!({ "row": row_num, "field": "name", "error": "Name is required" }));
            continue;
        }
        // Parse rupees string safely into integer paise without floating point!
        let fee_paise = match parse_rupees_to_paise(fee_str) {
            Some(p) if p >= 0 => p,
            _ => {
                errors.push(json!({ "row": row_num, "field": "fee_inr", "error": format!("Invalid INR fee '{fee_str}'") }));
                continue;
            }
        };
        let dur: i64 = match dur_str.parse::<i64>() {
            Ok(d) if (5..=360).contains(&d) => d,
            _ => {
                errors.push(json!({ "row": row_num, "field": "duration_minutes", "error": format!("Duration must be 5–360, got '{dur_str}'") }));
                continue;
            }
        };

        let exists: Option<String> = sqlx::query_scalar("SELECT id FROM procedures WHERE UPPER(code) = ?")
            .bind(&code)
            .fetch_optional(&pool)
            .await?;

        if exists.is_some() && req.duplicate_policy == "error" {
            errors.push(json!({ "row": row_num, "field": "code", "error": format!("Duplicate procedure code '{code}'") }));
            continue;
        }

        preview.push(json!({
            "row": row_num, "code": code, "name": name, "category": category,
            "fee_paise": fee_paise, "duration_minutes": dur, "requires_tooth": req_tooth,
            "action": if exists.is_some() { req.duplicate_policy.clone() } else { "insert".to_string() }
        }));
        valid_rows.push((code, name, category, fee_paise, dur, req_tooth));
    }

    let error_csv = if !errors.is_empty() {
        let rows: Vec<Vec<String>> = errors
            .iter()
            .map(|e| vec![e["row"].to_string(), e["field"].as_str().unwrap_or("").into(), e["error"].as_str().unwrap_or("").into()])
            .collect();
        build_csv(&["row", "field", "error"], &rows).unwrap_or_default()
    } else {
        String::new()
    };

    if req.dry_run {
        return Ok(Json(json!({
            "dry_run": true,
            "valid_count": valid_rows.len(),
            "error_count": errors.len(),
            "preview": preview,
            "errors": errors,
            "error_csv": error_csv,
        })));
    }

    // Refuse unsafe commits with errors — zero partial changes!
    if !errors.is_empty() {
        return Err(AppError::validation(
            "csv_text",
            format!("Import aborted: {} row error(s) found. No changes were saved.", errors.len()),
        )
        .with_context(json!({ "errors": errors, "error_csv": error_csv })));
    }

    let default_tax: Option<String> = sqlx::query_scalar("SELECT id FROM tax_profiles WHERE code = 'HEALTH_EXEMPT' LIMIT 1")
        .fetch_optional(&pool)
        .await?;
    let mut tx = pool.begin().await?;
    let now = now_utc_rfc3339();
    let mut inserted = 0i64;
    let mut updated = 0i64;
    let mut skipped = 0i64;
    for (code, name, cat, fee, dur, req_t) in valid_rows {
        let existing: Option<String> = sqlx::query_scalar("SELECT id FROM procedures WHERE UPPER(code) = ?")
            .bind(&code)
            .fetch_optional(&mut *tx)
            .await?;
        match (existing, req.duplicate_policy.as_str()) {
            (Some(_), "skip") => skipped += 1,
            (Some(eid), "update") => {
                sqlx::query("UPDATE procedures SET name=?, category=?, default_fee_paise=?, default_duration_minutes=?, requires_tooth=?, version=version+1, updated_at=? WHERE id=?")
                    .bind(&name).bind(&cat).bind(fee).bind(dur).bind(if req_t { 1 } else { 0 }).bind(&now).bind(&eid)
                    .execute(&mut *tx).await?;
                updated += 1;
            }
            (None, _) => {
                sqlx::query("INSERT INTO procedures (id, code, name, category, default_fee_paise, default_duration_minutes, requires_tooth, tax_profile_id, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
                    .bind(Uuid::new_v4().to_string()).bind(&code).bind(&name).bind(&cat).bind(fee).bind(dur).bind(if req_t { 1 } else { 0 }).bind(&default_tax).bind(&now).bind(&now)
                    .execute(&mut *tx).await?;
                inserted += 1;
            }
            _ => {}
        }
    }
    tx.commit().await?;

    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "procedure_import",
            entity_id: "csv",
            linked_ids: vec![],
            action: "import_csv",
            reason: "Reviewed procedure master CSV import",
            redacted_diff: json!({ "inserted": inserted, "updated": updated, "skipped": skipped }),
        },
    )
    .await;

    Ok(Json(json!({
        "dry_run": false,
        "inserted": inserted,
        "updated": updated,
        "skipped": skipped,
    })))
}

fn parse_rupees_to_paise(s: &str) -> Option<i64> {
    let clean = s.trim().replace([',', '₹', ' '], "");
    if clean.is_empty() {
        return None;
    }
    let parts: Vec<&str> = clean.split('.').collect();
    if parts.len() > 2 {
        return None;
    }
    let rupees: i64 = parts[0].parse().ok()?;
    let paise: i64 = if parts.len() == 2 {
        let p = parts[1];
        if p.len() == 1 {
            p.parse::<i64>().ok()? * 10
        } else if p.len() == 2 {
            p.parse::<i64>().ok()?
        } else {
            return None;
        }
    } else {
        0
    };
    Some(rupees * 100 + paise)
}

#[derive(Deserialize)]
pub struct CreateLeaveReq {
    pub user_id: String,
    pub start_date: String,
    pub end_date: String,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    #[serde(default)]
    pub reason: String,
}

pub async fn create_leave(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateLeaveReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/setup/leave").await?;
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO staff_leave (id, user_id, branch_id, start_date, end_date, start_time, end_time, reason, approved, created_by, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?)",
    )
    .bind(&id)
    .bind(&req.user_id)
    .bind(&auth.active_branch_id)
    .bind(&req.start_date)
    .bind(&req.end_date)
    .bind(&req.start_time)
    .bind(&req.end_time)
    .bind(&req.reason)
    .bind(&auth.user_id)
    .bind(now_utc_rfc3339())
    .execute(&pool)
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct CreateLabReq {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub contact_person: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default = "default_ta")]
    pub turnaround_days: i64,
}
fn default_ta() -> i64 { 5 }

pub async fn create_lab(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateLabReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/setup/labs").await?;
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query("INSERT INTO laboratories (id, code, name, contact_person, phone, turnaround_days, active, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, 1, ?, ?)")
        .bind(&id).bind(req.code.trim().to_uppercase()).bind(req.name.trim()).bind(&req.contact_person).bind(&req.phone).bind(req.turnaround_days).bind(&now).bind(&now)
        .execute(&pool).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct CreateUserReq {
    pub username: String,
    pub full_name: String,
    pub password: String,
    pub role: String,
    #[serde(default)]
    pub can_sign_clinical: bool,
    #[serde(default)]
    pub is_practitioner: bool,
    #[serde(default)]
    pub registration_number: String,
    #[serde(default)]
    pub speciality: String,
    #[serde(default)]
    pub qualification: String,
    #[serde(default)]
    pub all_branches_access: bool,
    pub default_branch_id: Option<String>,
}

pub async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateUserReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/setup/users").await?;
    if req.password.len() < 8 {
        return Err(AppError::validation("password", "Password must be at least 8 characters."));
    }
    // Admin-only role can never have clinical signing rights!
    let effective_sign = req.can_sign_clinical && matches!(req.role.as_str(), "dentist" | "clinic_owner") && req.is_practitioner;
    let id = Uuid::new_v4().to_string();
    let hash = hash_password(&req.password).map_err(|e| AppError::internal(&e))?;
    let branch_id = req.default_branch_id.unwrap_or_else(|| auth.active_branch_id.clone());
    let now = now_utc_rfc3339();
    sqlx::query(
        "INSERT INTO users (id, username, full_name, password_hash, role, can_sign_clinical, is_practitioner, registration_number, speciality, qualification, default_branch_id, all_branches_access, active, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?)",
    )
    .bind(&id)
    .bind(req.username.trim().to_lowercase())
    .bind(req.full_name.trim())
    .bind(&hash)
    .bind(&req.role)
    .bind(if effective_sign { 1 } else { 0 })
    .bind(if req.is_practitioner { 1 } else { 0 })
    .bind(&req.registration_number)
    .bind(&req.speciality)
    .bind(&req.qualification)
    .bind(&branch_id)
    .bind(if req.all_branches_access { 1 } else { 0 })
    .bind(&now)
    .bind(&now)
    .execute(&pool)
    .await?;
    sqlx::query("INSERT OR IGNORE INTO user_branches (user_id, branch_id) VALUES (?, ?)")
        .bind(&id)
        .bind(&branch_id)
        .execute(&pool)
        .await?;
    let _ = log_audit_pool(
        &pool,
        AuditEntry {
            auth: &auth,
            branch_id: Some(&branch_id),
            entity_type: "user",
            entity_id: &id,
            linked_ids: vec![],
            action: "create_user",
            reason: "Added staff account",
            redacted_diff: json!({ "username": req.username, "role": req.role, "can_sign_clinical": effective_sign }),
        },
    )
    .await;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct CreateChairReq {
    pub branch_id: String,
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
}

pub async fn create_chair(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateChairReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/setup/chairs").await?;
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query("INSERT INTO chairs (id, branch_id, code, name, description, display_order, active, created_at, updated_at) VALUES (?, ?, ?, ?, ?, 10, 1, ?, ?)")
        .bind(&id).bind(&req.branch_id).bind(req.code.trim().to_uppercase()).bind(req.name.trim()).bind(&req.description).bind(&now).bind(&now)
        .execute(&pool).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct CreateBranchReq {
    pub code: String,
    pub name: String,
    pub address_line1: String,
    pub city: String,
    pub state: String,
    pub state_code: String,
    pub pin_code: String,
    #[serde(default)]
    pub phone: String,
}

pub async fn create_branch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateBranchReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/setup/branches").await?;
    require_module_enabled(&pool, state.config.mode, &auth, "multi_clinic", "POST /api/v1/setup/branches").await?;
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query("INSERT INTO branches (id, code, name, address_line1, city, state, state_code, pin_code, phone, is_primary, active, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, 1, ?, ?)")
        .bind(&id).bind(req.code.trim().to_uppercase()).bind(req.name.trim()).bind(&req.address_line1).bind(&req.city).bind(&req.state).bind(&req.state_code).bind(&req.pin_code).bind(&req.phone).bind(&now).bind(&now)
        .execute(&pool).await?;
    for dow in 0..7i64 {
        sqlx::query("INSERT INTO clinic_hours (id, branch_id, day_of_week, is_open, open_time, close_time, break_start, break_end) VALUES (?, ?, ?, ?, '09:00', '20:00', '13:30', '14:30')")
            .bind(Uuid::new_v4().to_string()).bind(&id).bind(dow).bind(if dow == 6 { 0 } else { 1 }).execute(&pool).await?;
    }
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct ProcedureTemplateQuery {
    pub kind: Option<String>,
}

pub async fn csv_template(Query(_q): Query<ProcedureTemplateQuery>) -> &'static str {
    "code,name,category,fee_inr,duration_minutes,requires_tooth\nFILL02,Glass Ionomer Restoration,Restorative,1200.00,30,true\nCONS02,Second Opinion Consult,Consultation,700.00,25,false\n"
}
