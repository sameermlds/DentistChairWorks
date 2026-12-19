use crate::audit::{log_audit_tx, record_sync_change_tx, AuditEntry};
use crate::auth::authenticate_request;
use crate::db::series::next_document_number;
use crate::domain::dates::{financial_year_from_iso, now_utc_rfc3339, today_ist_str};
use crate::errors::{ApiResult, AppError};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct PatientListQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default = "default_limit")]
    pub limit: i64,
    #[serde(default)]
    pub include_merged: bool,
}
fn default_limit() -> i64 { 100 }

pub async fn list_patients(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PatientListQuery>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    let pattern = format!("%{}%", query.q.trim());
    let limit = query.limit.clamp(1, 200);
    let rows: Vec<(String, String, String, Option<String>, String, String, String, String, i64, String, String, i64, i64, i64, i64)> = if auth.all_branches_access {
        sqlx::query_as(
            "SELECT p.id, p.patient_number, p.full_name, p.date_of_birth, p.sex, p.phone,
                    p.preferred_language, p.guardian_name, p.has_medical_alert, p.status, p.primary_branch_id,
                    p.marketing_opt_out, p.legal_hold, p.contact_consent_sms, p.version
             FROM patients p
             WHERE (? = 1 OR p.status <> 'merged')
               AND (p.full_name LIKE ? OR p.phone LIKE ? OR p.patient_number LIKE ?)
             ORDER BY p.full_name ASC LIMIT ?",
        )
        .bind(if query.include_merged { 1 } else { 0 })
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(limit)
        .fetch_all(&pool)
        .await?
    } else {
        sqlx::query_as(
            "SELECT p.id, p.patient_number, p.full_name, p.date_of_birth, p.sex, p.phone,
                    p.preferred_language, p.guardian_name, p.has_medical_alert, p.status, p.primary_branch_id,
                    p.marketing_opt_out, p.legal_hold, p.contact_consent_sms, p.version
             FROM patients p
             WHERE p.primary_branch_id = ?
               AND (? = 1 OR p.status <> 'merged')
               AND (p.full_name LIKE ? OR p.phone LIKE ? OR p.patient_number LIKE ?)
             ORDER BY p.full_name ASC LIMIT ?",
        )
        .bind(&auth.active_branch_id)
        .bind(if query.include_merged { 1 } else { 0 })
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(limit)
        .fetch_all(&pool)
        .await?
    };

    Ok(Json(json!({
        "patients": rows.into_iter().map(|r| json!({
            "id": r.0, "patient_number": r.1, "full_name": r.2, "date_of_birth": r.3,
            "sex": r.4, "phone": r.5, "preferred_language": r.6, "guardian_name": r.7,
            "has_medical_alert": r.8 == 1, "status": r.9, "primary_branch_id": r.10,
            "marketing_opt_out": r.11 == 1, "legal_hold": r.12 == 1,
            "contact_consent_sms": r.13 == 1, "version": r.14,
        })).collect::<Vec<_>>()
    })))
}

pub async fn get_patient(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;

    #[derive(sqlx::FromRow)]
    struct PatientDetailRow {
        id: String, patient_number: String, primary_branch_id: String, full_name: String, date_of_birth: Option<String>,
        sex: String, phone: String, alternate_phone: String, email: String, address_line1: String, city: String,
        state: String, pin_code: String, preferred_language: String, guardian_name: String, guardian_relation: String,
        guardian_phone: String, contact_consent_sms: i64, contact_consent_call: i64, contact_consent_whatsapp_demo: i64,
        marketing_opt_out: i64, legal_hold: i64, legal_hold_reason: String, has_medical_alert: i64,
        status: String, merged_into_patient_id: Option<String>, version: i64,
    }
    let row: PatientDetailRow = sqlx::query_as(
        "SELECT id, patient_number, primary_branch_id, full_name, date_of_birth, sex, phone, alternate_phone, email,
                address_line1, city, state, pin_code, preferred_language, guardian_name, guardian_relation, guardian_phone,
                contact_consent_sms, contact_consent_call, contact_consent_whatsapp_demo, marketing_opt_out,
                legal_hold, legal_hold_reason, has_medical_alert, status, merged_into_patient_id, version
         FROM patients WHERE id = ?",
    )
    .bind(&id)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| AppError::not_found("Patient"))?;

    auth.require_branch(&pool, &row.primary_branch_id, "GET /api/v1/patients/:id").await?;

    let family: Vec<(String, String, String, String, String, i64)> = sqlx::query_as(
        "SELECT fl.related_patient_id, p.patient_number, p.full_name, p.phone, fl.relationship, fl.shares_phone
         FROM family_links fl JOIN patients p ON p.id = fl.related_patient_id
         WHERE fl.patient_id = ?",
    )
    .bind(&id)
    .fetch_all(&pool)
    .await?;

    let privacy_requests: Vec<(String, String, String, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT id, request_type, requester_name, requester_authority, scope_description, status, due_date
         FROM privacy_requests WHERE patient_id = ? ORDER BY created_at DESC",
    )
    .bind(&id)
    .fetch_all(&pool)
    .await?;

    let unallocated_advance: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(unallocated_paise), 0) FROM receipts WHERE patient_id = ? AND receipt_type = 'advance'",
    )
    .bind(&id)
    .fetch_one(&pool)
    .await
    .unwrap_or(0);

    let balance_due: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(balance_paise), 0) FROM invoices WHERE patient_id = ? AND status IN ('issued','part_paid')",
    )
    .bind(&id)
    .fetch_one(&pool)
    .await
    .unwrap_or(0);

    // Non-clinical visits summary safe for front-desk
    let appointments: Vec<(String, String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT a.id, a.appt_date, a.start_time, a.end_time, a.status, a.reason, u.full_name, c.name
         FROM appointments a JOIN users u ON u.id = a.dentist_id JOIN chairs c ON c.id = a.chair_id
         WHERE a.patient_id = ? ORDER BY a.appt_date DESC, a.start_time DESC LIMIT 30",
    )
    .bind(&id)
    .fetch_all(&pool)
    .await?;

    // Medical alert banner only for authorized clinical roles! Reception sees only boolean flag.
    let alert_banner: Option<String> = if auth.has_clinical_read() {
        sqlx::query_scalar("SELECT alerts_text FROM medical_histories WHERE patient_id = ? ORDER BY updated_at DESC LIMIT 1")
            .bind(&id)
            .fetch_optional(&pool)
            .await?
    } else {
        None
    };

    Ok(Json(json!({
        "patient": {
            "id": row.id, "patient_number": row.patient_number, "primary_branch_id": row.primary_branch_id, "full_name": row.full_name,
            "date_of_birth": row.date_of_birth, "sex": row.sex, "phone": row.phone, "alternate_phone": row.alternate_phone, "email": row.email,
            "address_line1": row.address_line1, "city": row.city, "state": row.state, "pin_code": row.pin_code,
            "preferred_language": row.preferred_language, "guardian_name": row.guardian_name, "guardian_relation": row.guardian_relation, "guardian_phone": row.guardian_phone,
            "contact_consent_sms": row.contact_consent_sms == 1, "contact_consent_call": row.contact_consent_call == 1,
            "contact_consent_whatsapp_demo": row.contact_consent_whatsapp_demo == 1, "marketing_opt_out": row.marketing_opt_out == 1,
            "legal_hold": row.legal_hold == 1, "legal_hold_reason": row.legal_hold_reason,
            "has_medical_alert": row.has_medical_alert == 1, "status": row.status, "merged_into_patient_id": row.merged_into_patient_id, "version": row.version,
            "clinical_alert_text": alert_banner,
        },
        "financial_summary": {
            "unallocated_advance_paise": unallocated_advance,
            "outstanding_balance_paise": balance_due,
        },
        "family_links": family.into_iter().map(|f| json!({
            "related_patient_id": f.0, "patient_number": f.1, "full_name": f.2, "phone": f.3,
            "relationship": f.4, "shares_phone": f.5 == 1
        })).collect::<Vec<_>>(),
        "privacy_requests": privacy_requests.into_iter().map(|pr| json!({
            "id": pr.0, "request_type": pr.1, "requester_name": pr.2, "requester_authority": pr.3,
            "scope_description": pr.4, "status": pr.5, "due_date": pr.6
        })).collect::<Vec<_>>(),
        "appointments": appointments.into_iter().map(|a| json!({
            "id": a.0, "appt_date": a.1, "start_time": a.2, "end_time": a.3,
            "status": a.4, "reason": a.5, "dentist_name": a.6, "chair_name": a.7
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct CreatePatientReq {
    pub full_name: String,
    pub date_of_birth: Option<String>,
    #[serde(default = "default_sex")]
    pub sex: String,
    pub phone: String,
    #[serde(default)]
    pub alternate_phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub address_line1: String,
    #[serde(default = "default_city")]
    pub city: String,
    #[serde(default = "default_state")]
    pub state: String,
    #[serde(default)]
    pub pin_code: String,
    #[serde(default = "default_lang")]
    pub preferred_language: String,
    #[serde(default)]
    pub guardian_name: String,
    #[serde(default)]
    pub guardian_relation: String,
    #[serde(default)]
    pub guardian_phone: String,
    pub referral_source_id: Option<String>,
    #[serde(default = "default_true")]
    pub contact_consent_call: bool,
    #[serde(default)]
    pub contact_consent_sms: bool,
    #[serde(default)]
    pub contact_consent_whatsapp_demo: bool,
    pub related_patient_id: Option<String>,
    pub relationship: Option<String>,
}
fn default_sex() -> String { "unspecified".into() }
fn default_city() -> String { "Thane".into() }
fn default_state() -> String { "Maharashtra".into() }
fn default_lang() -> String { "en".into() }
fn default_true() -> bool { true }

pub async fn create_patient(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreatePatientReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["receptionist", "dentist", "clinic_owner", "assistant", "billing"], "POST /api/v1/patients").await?;

    if req.full_name.trim().is_empty() {
        return Err(AppError::validation("full_name", "Patient full name is required."));
    }
    if req.phone.trim().len() < 8 {
        return Err(AppError::validation("phone", "Enter a valid contact phone number."));
    }

    let branch_code: String = sqlx::query_scalar("SELECT code FROM branches WHERE id = ?")
        .bind(&auth.active_branch_id)
        .fetch_one(&pool)
        .await?;
    let today = today_ist_str();
    let fy = financial_year_from_iso(&today);
    let now = now_utc_rfc3339();
    let id = Uuid::new_v4().to_string();

    let mut tx = pool.begin().await?;
    let patient_number = next_document_number(&mut tx, &auth.active_branch_id, &branch_code, &fy, "patient").await?;

    sqlx::query(
        "INSERT INTO patients (id, patient_number, primary_branch_id, full_name, date_of_birth, sex, phone, alternate_phone, email,
         address_line1, city, state, pin_code, preferred_language, guardian_name, guardian_relation, guardian_phone,
         referral_source_id, contact_consent_sms, contact_consent_call, contact_consent_whatsapp_demo,
         privacy_notice_ack_at, status, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'active', ?, ?, ?)",
    )
    .bind(&id)
    .bind(&patient_number)
    .bind(&auth.active_branch_id)
    .bind(req.full_name.trim())
    .bind(&req.date_of_birth)
    .bind(&req.sex)
    .bind(req.phone.trim())
    .bind(&req.alternate_phone)
    .bind(&req.email)
    .bind(&req.address_line1)
    .bind(&req.city)
    .bind(&req.state)
    .bind(&req.pin_code)
    .bind(&req.preferred_language)
    .bind(&req.guardian_name)
    .bind(&req.guardian_relation)
    .bind(&req.guardian_phone)
    .bind(&req.referral_source_id)
    .bind(if req.contact_consent_sms { 1 } else { 0 })
    .bind(if req.contact_consent_call { 1 } else { 0 })
    .bind(if req.contact_consent_whatsapp_demo { 1 } else { 0 })
    .bind(&now)
    .bind(&auth.user_id)
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await?;

    // Initialize medical history as 'unknown' (never assumed 'none reported'!)
    sqlx::query(
        "INSERT INTO medical_histories (id, patient_id, allergies_status, medications_status, conditions_status, recorded_date, recorded_by, created_at, updated_at)
         VALUES (?, ?, 'unknown', 'unknown', 'unknown', ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&id)
    .bind(&today)
    .bind(&auth.user_id)
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await?;

    if let Some(rel_id) = req.related_patient_id {
        let rel = req.relationship.unwrap_or_else(|| "family".to_string());
        sqlx::query("INSERT OR IGNORE INTO family_links (id, patient_id, related_patient_id, relationship, shares_phone, created_by, created_at) VALUES (?, ?, ?, ?, 1, ?, ?)")
            .bind(Uuid::new_v4().to_string()).bind(&id).bind(&rel_id).bind(&rel).bind(&auth.user_id).bind(&now)
            .execute(&mut *tx).await?;
        sqlx::query("INSERT OR IGNORE INTO family_links (id, patient_id, related_patient_id, relationship, shares_phone, created_by, created_at) VALUES (?, ?, ?, ?, 1, ?, ?)")
            .bind(Uuid::new_v4().to_string()).bind(&rel_id).bind(&id).bind(&rel).bind(&auth.user_id).bind(&now)
            .execute(&mut *tx).await?;
    }

    log_audit_tx(
        &mut tx,
        AuditEntry {
            auth: &auth,
            branch_id: Some(&auth.active_branch_id),
            entity_type: "patient",
            entity_id: &id,
            linked_ids: vec![],
            action: "register",
            reason: "Registered new patient",
            redacted_diff: json!({ "patient_number": patient_number }),
        },
    )
    .await?;

    record_sync_change_tx(
        &mut tx,
        "patient_summary",
        &id,
        &auth.active_branch_id,
        "upsert",
        1,
        "operational",
        json!({ "id": id, "patient_number": patient_number, "full_name": req.full_name.trim() }),
    )
    .await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "patient_number": patient_number, "full_name": req.full_name.trim() })),
    ))
}

#[derive(Deserialize)]
pub struct DupQuery {
    pub phone: String,
    #[serde(default)]
    pub name: String,
}

pub async fn find_duplicates(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<DupQuery>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let _auth = authenticate_request(&pool, &headers, false, false).await?;
    let phone = q.phone.trim();
    let name_pat = format!("%{}%", q.name.trim());
    let rows: Vec<(String, String, String, Option<String>, String, String)> = sqlx::query_as(
        "SELECT id, patient_number, full_name, date_of_birth, phone, status FROM patients
         WHERE status = 'active' AND (phone = ? OR (? <> '' AND full_name LIKE ?)) LIMIT 15",
    )
    .bind(phone)
    .bind(q.name.trim())
    .bind(&name_pat)
    .fetch_all(&pool)
    .await?;
    Ok(Json(json!({
        "matches": rows.into_iter().map(|r| json!({
            "id": r.0, "patient_number": r.1, "full_name": r.2, "date_of_birth": r.3, "phone": r.4, "status": r.5,
            "note": "Shared phone number is allowed for family members. Only merge true duplicates."
        })).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
pub struct MergePatientsReq {
    pub source_patient_id: String,
    pub target_patient_id: String,
    pub reason: String,
}

pub async fn merge_patients(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<MergePatientsReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "admin_only"], "POST /api/v1/patients/merge").await?;
    if req.source_patient_id == req.target_patient_id {
        return Err(AppError::validation("target_patient_id", "Source and target patients must be different."));
    }
    if req.reason.trim().len() < 5 {
        return Err(AppError::validation("reason", "Provide a clear review reason for merging records."));
    }
    let now = now_utc_rfc3339();
    let mut tx = pool.begin().await?;
    let src: (String, String, String) = sqlx::query_as("SELECT patient_number, full_name, phone FROM patients WHERE id = ? AND status = 'active'")
        .bind(&req.source_patient_id).fetch_optional(&mut *tx).await?
        .ok_or_else(|| AppError::not_found("Source patient"))?;
    let tgt: (String, String) = sqlx::query_as("SELECT patient_number, full_name FROM patients WHERE id = ? AND status = 'active'")
        .bind(&req.target_patient_id).fetch_optional(&mut *tx).await?
        .ok_or_else(|| AppError::not_found("Target patient"))?;

    let snapshot = json!({ "source_number": src.0, "source_name": src.1, "source_phone": src.2 }).to_string();
    // Repoint linked operational/billing records while preserving source patient row & identifier!
    for table in ["appointments", "treatment_plans", "invoices", "receipts", "lab_cases", "recalls", "documents", "tooth_findings", "clinical_notes", "patient_consents"] {
        sqlx::query(&format!("UPDATE {table} SET patient_id = ? WHERE patient_id = ?"))
            .bind(&req.target_patient_id)
            .bind(&req.source_patient_id)
            .execute(&mut *tx)
            .await
            .ok(); // Ignore trigger-protected signed notes — preserve original link safely
    }
    sqlx::query("UPDATE patients SET status = 'merged', merged_into_patient_id = ?, version = version + 1, updated_at = ? WHERE id = ?")
        .bind(&req.target_patient_id)
        .bind(&now)
        .bind(&req.source_patient_id)
        .execute(&mut *tx)
        .await?;
    let merge_id = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO patient_merge_history (id, source_patient_id, target_patient_id, source_patient_number, target_patient_number, reason, snapshot_json, merged_by, merged_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&merge_id)
    .bind(&req.source_patient_id)
    .bind(&req.target_patient_id)
    .bind(&src.0)
    .bind(&tgt.0)
    .bind(req.reason.trim())
    .bind(&snapshot)
    .bind(&auth.user_id)
    .bind(&now)
    .execute(&mut *tx)
    .await?;

    log_audit_tx(
        &mut tx,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "patient_merge",
            entity_id: &merge_id,
            linked_ids: vec![req.source_patient_id, req.target_patient_id],
            action: "merge",
            reason: req.reason.trim(),
            redacted_diff: json!({ "source_number": src.0, "target_number": tgt.0 }),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "merge_id": merge_id, "preserved_source_number": src.0, "target_number": tgt.0 })))
}

#[derive(Deserialize)]
pub struct PrivacyReq {
    pub request_type: String,
    pub requester_name: String,
    pub requester_authority: String,
    pub scope_description: String,
    pub due_date: Option<String>,
}

pub async fn create_privacy_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    Json(req): Json<PrivacyReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO privacy_requests (id, patient_id, branch_id, request_type, requester_name, requester_authority, scope_description, status, due_date, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 'received', ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&patient_id)
    .bind(&auth.active_branch_id)
    .bind(&req.request_type)
    .bind(req.requester_name.trim())
    .bind(req.requester_authority.trim())
    .bind(req.scope_description.trim())
    .bind(&req.due_date)
    .bind(&auth.user_id)
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await?;

    if req.request_type == "consent_withdrawal" {
        sqlx::query("UPDATE patients SET marketing_opt_out = 1, contact_consent_sms = 0, updated_at = ? WHERE id = ?")
            .bind(&now)
            .bind(&patient_id)
            .execute(&mut *tx)
            .await?;
    }

    log_audit_tx(
        &mut tx,
        AuditEntry {
            auth: &auth,
            branch_id: None,
            entity_type: "privacy_request",
            entity_id: &id,
            linked_ids: vec![patient_id],
            action: "create",
            reason: &format!("Logged {} request", req.request_type),
            redacted_diff: json!({ "request_type": req.request_type }),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct LinkFamilyReq {
    pub related_patient_id: String,
    pub relationship: String,
    #[serde(default = "default_true")]
    pub shares_phone: bool,
}

pub async fn link_family(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    Json(req): Json<LinkFamilyReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    let now = now_utc_rfc3339();
    sqlx::query("INSERT OR IGNORE INTO family_links (id, patient_id, related_patient_id, relationship, shares_phone, created_by, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(Uuid::new_v4().to_string()).bind(&patient_id).bind(&req.related_patient_id).bind(&req.relationship).bind(if req.shares_phone { 1 } else { 0 }).bind(&auth.user_id).bind(&now)
        .execute(&pool).await?;
    sqlx::query("INSERT OR IGNORE INTO family_links (id, patient_id, related_patient_id, relationship, shares_phone, created_by, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(Uuid::new_v4().to_string()).bind(&req.related_patient_id).bind(&patient_id).bind(&req.relationship).bind(if req.shares_phone { 1 } else { 0 }).bind(&auth.user_id).bind(&now)
        .execute(&pool).await?;
    Ok(Json(json!({ "ok": true })))
}

// ---------------- Enquiries ----------------

pub async fn list_enquiries(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    let rows: Vec<(String, String, String, String, String, String, Option<String>, String, Option<String>, String)> = sqlx::query_as(
        "SELECT id, full_name, phone, concern_summary, call_outcome, non_conversion_reason, follow_up_date, status, converted_patient_id, created_at
         FROM enquiries WHERE branch_id = ? ORDER BY created_at DESC LIMIT 100",
    )
    .bind(&auth.active_branch_id)
    .fetch_all(&pool)
    .await?;
    Ok(Json(json!({
        "enquiries": rows.into_iter().map(|r| json!({
            "id": r.0, "full_name": r.1, "phone": r.2, "concern_summary": r.3,
            "call_outcome": r.4, "non_conversion_reason": r.5, "follow_up_date": r.6,
            "status": r.7, "converted_patient_id": r.8, "created_at": r.9
        })).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
pub struct CreateEnquiryReq {
    pub full_name: String,
    pub phone: String,
    pub referral_source_id: Option<String>,
    #[serde(default)]
    pub concern_summary: String,
    #[serde(default = "default_outcome")]
    pub call_outcome: String,
    #[serde(default)]
    pub non_conversion_reason: String,
    pub follow_up_date: Option<String>,
}
fn default_outcome() -> String { "new".into() }

pub async fn create_enquiry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateEnquiryReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query(
        "INSERT INTO enquiries (id, branch_id, full_name, phone, referral_source_id, concern_summary, call_outcome, non_conversion_reason, follow_up_date, assigned_to, status, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'open', ?, ?, ?)",
    )
    .bind(&id)
    .bind(&auth.active_branch_id)
    .bind(req.full_name.trim())
    .bind(req.phone.trim())
    .bind(&req.referral_source_id)
    .bind(&req.concern_summary)
    .bind(&req.call_outcome)
    .bind(&req.non_conversion_reason)
    .bind(&req.follow_up_date)
    .bind(&auth.user_id)
    .bind(&auth.user_id)
    .bind(&now)
    .bind(&now)
    .execute(&pool)
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn convert_enquiry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    let enq: (String, String, Option<String>, String) = sqlx::query_as(
        "SELECT full_name, phone, referral_source_id, branch_id FROM enquiries WHERE id = ? AND status <> 'converted'",
    )
    .bind(&id)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| AppError::not_found("Open enquiry"))?;

    let branch_code: String = sqlx::query_scalar("SELECT code FROM branches WHERE id = ?")
        .bind(&enq.3).fetch_one(&pool).await?;
    let today = today_ist_str();
    let fy = financial_year_from_iso(&today);
    let now = now_utc_rfc3339();
    let pid = Uuid::new_v4().to_string();

    let mut tx = pool.begin().await?;
    let pnum = next_document_number(&mut tx, &enq.3, &branch_code, &fy, "patient").await?;
    sqlx::query(
        "INSERT INTO patients (id, patient_number, primary_branch_id, full_name, phone, referral_source_id, privacy_notice_ack_at, status, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, 'active', ?, ?, ?)",
    )
    .bind(&pid).bind(&pnum).bind(&enq.3).bind(&enq.0).bind(&enq.1).bind(&enq.2).bind(&now).bind(&auth.user_id).bind(&now).bind(&now)
    .execute(&mut *tx).await?;
    sqlx::query("INSERT INTO medical_histories (id, patient_id, allergies_status, medications_status, conditions_status, recorded_date, recorded_by, created_at, updated_at) VALUES (?, ?, 'unknown', 'unknown', 'unknown', ?, ?, ?, ?)")
        .bind(Uuid::new_v4().to_string()).bind(&pid).bind(&today).bind(&auth.user_id).bind(&now).bind(&now)
        .execute(&mut *tx).await?;
    sqlx::query("UPDATE enquiries SET status = 'converted', call_outcome = 'converted', converted_patient_id = ?, updated_at = ? WHERE id = ?")
        .bind(&pid).bind(&now).bind(&id).execute(&mut *tx).await?;
    log_audit_tx(
        &mut tx,
        AuditEntry {
            auth: &auth,
            branch_id: Some(&enq.3),
            entity_type: "enquiry",
            entity_id: &id,
            linked_ids: vec![pid.clone()],
            action: "convert_to_patient",
            reason: "Converted enquiry to patient without duplicate entry",
            redacted_diff: json!({ "patient_number": pnum }),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "patient_id": pid, "patient_number": pnum })))
}
