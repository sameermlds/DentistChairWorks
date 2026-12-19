use crate::audit::{log_audit_tx, AuditEntry};
use crate::auth::{authenticate_request, sha256_hex};
use crate::db::series::next_document_number;
use crate::domain::dates::{financial_year_from_iso, now_utc_rfc3339, today_ist_str};
use crate::domain::fdi::validate_tooth_spec;
use crate::errors::{ApiResult, AppError};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

pub async fn list_patient_plans(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    auth.require_clinical_read(&pool, "GET /api/v1/treatment/patients/:id/plans").await?;

    let plans: Vec<(String, String, String, String, String, i64, String, Option<String>, i64, String, String, String)> = sqlx::query_as(
        "SELECT id, plan_number, title, option_group, option_label, plan_version, status, valid_until, concession_paise, notes, created_at, updated_at
         FROM treatment_plans WHERE patient_id = ? ORDER BY created_at DESC",
    )
    .bind(&patient_id)
    .fetch_all(&pool)
    .await?;

    let mut out = Vec::new();
    for p in plans {
        #[derive(sqlx::FromRow)]
        struct PlanItemRow {
            id: String, stage_order: i64, stage_label: String, procedure_id: Option<String>,
            procedure_code: String, procedure_name: String, tooth_fdi: String, surfaces: String,
            provider_id: Option<String>, quantity_milli: i64, unit_fee_paise: i64, concession_paise: i64,
            line_total_paise: i64, acceptance_status: String, work_status: String,
            completed_note_id: Option<String>, billed_invoice_item_id: Option<String>,
        }
        let items: Vec<PlanItemRow> = sqlx::query_as(
            "SELECT id, stage_order, stage_label, procedure_id, procedure_code, procedure_name, tooth_fdi, surfaces,
                    provider_id, quantity_milli, unit_fee_paise, concession_paise, line_total_paise,
                    acceptance_status, work_status, completed_note_id, billed_invoice_item_id
             FROM treatment_plan_items WHERE plan_id = ? ORDER BY stage_order ASC, created_at ASC",
        )
        .bind(&p.0)
        .fetch_all(&pool)
        .await?;

        let consents: Vec<(String, i64, String, String, String, i64, String, String)> = sqlx::query_as(
            "SELECT id, COALESCE(plan_version,1), template_title, signer_name, signer_relation, guardian_authority_verified, status, recorded_at
             FROM patient_consents WHERE plan_id = ? ORDER BY recorded_at DESC",
        )
        .bind(&p.0)
        .fetch_all(&pool)
        .await?;

        let total_paise: i64 = items.iter().map(|i| i.line_total_paise).sum();
        let accepted_paise: i64 = items.iter().filter(|i| i.acceptance_status == "accepted").map(|i| i.line_total_paise).sum();
        let planned_unbilled_paise: i64 = items.iter().filter(|i| i.acceptance_status == "accepted" && i.billed_invoice_item_id.is_none()).map(|i| i.line_total_paise).sum();

        out.push(json!({
            "id": p.0, "plan_number": p.1, "title": p.2, "option_group": p.3, "option_label": p.4,
            "plan_version": p.5, "status": p.6, "valid_until": p.7, "concession_paise": p.8,
            "notes": p.9, "created_at": p.10, "updated_at": p.11,
            "estimate_total_paise": total_paise,
            "accepted_total_paise": accepted_paise,
            "still_planned_unbilled_paise": planned_unbilled_paise,
            "has_current_version_consent": consents.iter().any(|c| c.1 == p.5 && c.6 == "active"),
            "items": items.into_iter().map(|i| json!({
                "id": i.id, "stage_order": i.stage_order, "stage_label": i.stage_label, "procedure_id": i.procedure_id,
                "procedure_code": i.procedure_code, "procedure_name": i.procedure_name, "tooth_fdi": i.tooth_fdi, "surfaces": i.surfaces,
                "provider_id": i.provider_id, "quantity_milli": i.quantity_milli, "unit_fee_paise": i.unit_fee_paise,
                "concession_paise": i.concession_paise, "line_total_paise": i.line_total_paise,
                "acceptance_status": i.acceptance_status, "work_status": i.work_status,
                "completed_note_id": i.completed_note_id, "billed_invoice_item_id": i.billed_invoice_item_id
            })).collect::<Vec<_>>(),
            "consents": consents.into_iter().map(|c| json!({
                "id": c.0, "plan_version": c.1, "template_title": c.2, "signer_name": c.3,
                "signer_relation": c.4, "guardian_authority_verified": c.5 == 1,
                "status": c.6, "recorded_at": c.7
            })).collect::<Vec<_>>(),
        }));
    }

    Ok(Json(json!({ "plans": out })))
}

#[derive(Deserialize)]
pub struct PlanItemInput {
    pub stage_label: String,
    pub procedure_id: Option<String>,
    pub procedure_code: String,
    pub procedure_name: String,
    #[serde(default = "default_none")]
    pub tooth_fdi: String,
    #[serde(default = "default_whole")]
    pub surfaces: String,
    pub unit_fee_paise: i64,
    #[serde(default)]
    pub concession_paise: i64,
    pub tax_profile_id: Option<String>,
}
fn default_none() -> String { "NONE".into() }
fn default_whole() -> String { "WHOLE".into() }

#[derive(Deserialize)]
pub struct CreatePlanReq {
    pub title: String,
    #[serde(default = "default_opt")]
    pub option_label: String,
    pub valid_until: Option<String>,
    #[serde(default)]
    pub notes: String,
    pub items: Vec<PlanItemInput>,
}
fn default_opt() -> String { "Recommended".into() }

pub async fn create_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    Json(req): Json<CreatePlanReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    if !auth.has_clinical_write() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only a dentist can create treatment plans."));
    }
    if req.title.trim().is_empty() || req.items.is_empty() {
        return Err(AppError::validation("title", "Provide a plan title and at least one stage/item."));
    }
    let branch_code: String = sqlx::query_scalar("SELECT code FROM branches WHERE id = ?")
        .bind(&auth.active_branch_id).fetch_one(&pool).await?;
    let today = today_ist_str();
    let fy = financial_year_from_iso(&today);
    let now = now_utc_rfc3339();
    let plan_id = Uuid::new_v4().to_string();

    let mut tx = pool.begin().await?;
    let plan_number = next_document_number(&mut tx, &auth.active_branch_id, &branch_code, &fy, "estimate").await?;
    sqlx::query(
        "INSERT INTO treatment_plans (id, plan_number, patient_id, branch_id, title, option_group, option_label, plan_version, status, valid_until, notes, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, 'primary', ?, 1, 'presented', ?, ?, ?, ?, ?)",
    )
    .bind(&plan_id).bind(&plan_number).bind(&patient_id).bind(&auth.active_branch_id)
    .bind(req.title.trim()).bind(&req.option_label).bind(&req.valid_until)
    .bind(&req.notes).bind(&auth.user_id).bind(&now).bind(&now)
    .execute(&mut *tx).await?;

    let mut item_ids = Vec::new();
    for (idx, item) in req.items.iter().enumerate() {
        let tooth = validate_tooth_spec(&item.tooth_fdi).map_err(|e| AppError::validation("tooth_fdi", e))?;
        let line_total = (item.unit_fee_paise - item.concession_paise).max(0);
        let iid = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO treatment_plan_items (id, plan_id, plan_version, stage_order, stage_label, procedure_id, procedure_code, procedure_name, tooth_fdi, surfaces, provider_id, quantity_milli, unit_fee_paise, concession_paise, line_total_paise, tax_profile_id, acceptance_status, work_status, created_at, updated_at)
             VALUES (?, ?, 1, ?, ?, ?, ?, ?, ?, ?, ?, 1000, ?, ?, ?, ?, 'proposed', 'planned', ?, ?)",
        )
        .bind(&iid).bind(&plan_id).bind((idx + 1) as i64).bind(&item.stage_label)
        .bind(&item.procedure_id).bind(item.procedure_code.trim().to_uppercase()).bind(item.procedure_name.trim())
        .bind(&tooth).bind(&item.surfaces).bind(&auth.user_id)
        .bind(item.unit_fee_paise).bind(item.concession_paise).bind(line_total)
        .bind(&item.tax_profile_id).bind(&now).bind(&now)
        .execute(&mut *tx).await?;

        // Reflect proposed work on odontogram
        if tooth != "NONE" {
            sqlx::query(
                "INSERT INTO tooth_findings (id, patient_id, branch_id, tooth_fdi, surfaces, category, condition_code, condition_label, notes, recorded_date, linked_plan_item_id, recorded_by, created_at)
                 VALUES (?, ?, ?, ?, ?, 'proposed', ?, ?, 'From treatment plan estimate', ?, ?, ?, ?)",
            )
            .bind(Uuid::new_v4().to_string()).bind(&patient_id).bind(&auth.active_branch_id)
            .bind(&tooth).bind(&item.surfaces).bind(&item.procedure_code).bind(&item.procedure_name)
            .bind(&today).bind(&iid).bind(&auth.user_id).bind(&now)
            .execute(&mut *tx).await?;
        }
        item_ids.push(iid);
    }

    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "treatment_plan",
        entity_id: &plan_id,
        linked_ids: vec![patient_id],
        action: "create_estimate",
        reason: "Created treatment plan estimate (does not affect earned revenue)",
        redacted_diff: json!({ "plan_number": plan_number, "items_count": req.items.len() }),
    }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": plan_id, "plan_number": plan_number, "item_ids": item_ids }))))
}

#[derive(Deserialize)]
pub struct DecideItemReq {
    pub acceptance_status: String, // accepted, refused, deferred
}

pub async fn decide_plan_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(item_id): Path<String>,
    Json(req): Json<DecideItemReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    if !auth.has_clinical_write() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only authorized clinicians can record patient acceptance."));
    }
    let row: (String, i64) = sqlx::query_as("SELECT plan_id, plan_version FROM treatment_plan_items WHERE id = ?")
        .bind(&item_id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Plan item"))?;
    let now = now_utc_rfc3339();
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE treatment_plan_items SET acceptance_status = ?, updated_at = ? WHERE id = ?")
        .bind(&req.acceptance_status).bind(&now).bind(&item_id).execute(&mut *tx).await?;

    let statuses: Vec<String> = sqlx::query_scalar("SELECT acceptance_status FROM treatment_plan_items WHERE plan_id = ?")
        .bind(&row.0).fetch_all(&mut *tx).await?;
    let all_acc = statuses.iter().all(|s| s == "accepted");
    let any_acc = statuses.iter().any(|s| s == "accepted");
    let new_pstatus = if all_acc { "accepted" } else if any_acc { "partially_accepted" } else { "presented" };
    sqlx::query("UPDATE treatment_plans SET status = ?, updated_at = ? WHERE id = ?")
        .bind(new_pstatus).bind(&now).bind(&row.0).execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "treatment_plan_item",
        entity_id: &item_id,
        linked_ids: vec![row.0],
        action: &format!("item_{}", req.acceptance_status),
        reason: "Recorded patient decision on plan item",
        redacted_diff: json!({ "acceptance_status": req.acceptance_status, "plan_status": new_pstatus }),
    }).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "plan_status": new_pstatus })))
}

#[derive(Deserialize)]
pub struct RecordConsentReq {
    pub template_id: Option<String>,
    pub template_title: String,
    #[serde(default = "default_ver")]
    pub template_version: String,
    pub consent_text_snapshot: String,
    pub signer_name: String,
    #[serde(default = "default_self")]
    pub signer_relation: String,
    #[serde(default)]
    pub guardian_authority_verified: bool,
}
fn default_ver() -> String { "v1.0".into() }
fn default_self() -> String { "self".into() }

pub async fn record_plan_consent(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(plan_id): Path<String>,
    Json(req): Json<RecordConsentReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    if !auth.has_clinical_read() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only clinical staff can record treatment consent."));
    }
    let plan: (String, String, i64) = sqlx::query_as("SELECT patient_id, branch_id, plan_version FROM treatment_plans WHERE id = ?")
        .bind(&plan_id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Treatment plan"))?;
    if req.signer_name.trim().is_empty() {
        return Err(AppError::validation("signer_name", "Signer name is required."));
    }
    if req.signer_relation != "self" && !req.guardian_authority_verified {
        return Err(AppError::validation("guardian_authority_verified", "Confirm guardian authority when signing on behalf of a patient."));
    }
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    let hash = sha256_hex(&format!("{}|{}|{}|{}|{}", plan_id, plan.2, req.signer_name, req.consent_text_snapshot, now));
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO patient_consents (id, patient_id, branch_id, plan_id, plan_version, template_id, template_title, template_version, purpose, consent_text_snapshot, signer_name, signer_relation, guardian_authority_verified, status, content_hash, recorded_by, recorded_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'treatment', ?, ?, ?, ?, 'active', ?, ?, ?)",
    )
    .bind(&id).bind(&plan.0).bind(&plan.1).bind(&plan_id).bind(plan.2)
    .bind(&req.template_id).bind(&req.template_title).bind(&req.template_version)
    .bind(&req.consent_text_snapshot).bind(req.signer_name.trim()).bind(&req.signer_relation)
    .bind(if req.guardian_authority_verified { 1 } else { 0 }).bind(&hash).bind(&auth.user_id).bind(&now)
    .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: Some(&plan.1),
        entity_type: "consent",
        entity_id: &id,
        linked_ids: vec![plan_id, plan.0],
        action: "record_consent",
        reason: "Captured informed consent linked to exact plan version",
        redacted_diff: json!({ "plan_version": plan.2, "signer_relation": req.signer_relation, "content_hash": hash }),
    }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "plan_version": plan.2, "content_hash": hash }))))
}

#[derive(Deserialize)]
pub struct BumpPlanVersionReq {
    pub reason: String,
    pub additional_item: Option<PlanItemInput>,
}

/// Scope change bumps plan version and marks prior consent as superseded, requiring reconfirmation.
pub async fn bump_plan_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(plan_id): Path<String>,
    Json(req): Json<BumpPlanVersionReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    if !auth.has_clinical_write() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only a dentist can revise treatment plans."));
    }
    let now = now_utc_rfc3339();
    let mut tx = pool.begin().await?;
    let plan: (String, i64) = sqlx::query_as("SELECT patient_id, plan_version FROM treatment_plans WHERE id = ?")
        .bind(&plan_id).fetch_optional(&mut *tx).await?.ok_or_else(|| AppError::not_found("Treatment plan"))?;
    let new_ver = plan.1 + 1;
    sqlx::query("UPDATE treatment_plans SET plan_version = ?, version = version + 1, updated_at = ? WHERE id = ?")
        .bind(new_ver).bind(&now).bind(&plan_id).execute(&mut *tx).await?;
    sqlx::query("UPDATE patient_consents SET status = 'superseded' WHERE plan_id = ? AND plan_version < ? AND status = 'active'")
        .bind(&plan_id).bind(new_ver).execute(&mut *tx).await?;
    if let Some(item) = req.additional_item {
        let tooth = validate_tooth_spec(&item.tooth_fdi).map_err(|e| AppError::validation("tooth_fdi", e))?;
        let line_total = (item.unit_fee_paise - item.concession_paise).max(0);
        sqlx::query(
            "INSERT INTO treatment_plan_items (id, plan_id, plan_version, stage_order, stage_label, procedure_id, procedure_code, procedure_name, tooth_fdi, surfaces, provider_id, quantity_milli, unit_fee_paise, concession_paise, line_total_paise, tax_profile_id, acceptance_status, work_status, created_at, updated_at)
             VALUES (?, ?, ?, 99, ?, ?, ?, ?, ?, ?, ?, 1000, ?, ?, ?, ?, 'proposed', 'planned', ?, ?)",
        )
        .bind(Uuid::new_v4().to_string()).bind(&plan_id).bind(new_ver).bind(&item.stage_label)
        .bind(&item.procedure_id).bind(item.procedure_code.trim().to_uppercase()).bind(item.procedure_name.trim())
        .bind(&tooth).bind(&item.surfaces).bind(&auth.user_id)
        .bind(item.unit_fee_paise).bind(item.concession_paise).bind(line_total)
        .bind(&item.tax_profile_id).bind(&now).bind(&now)
        .execute(&mut *tx).await?;
    }
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "treatment_plan",
        entity_id: &plan_id,
        linked_ids: vec![plan.0],
        action: "scope_change_new_version",
        reason: &req.reason,
        redacted_diff: json!({ "new_plan_version": new_ver, "reconsent_required": true }),
    }).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "plan_version": new_ver, "reconsent_required": true })))
}
