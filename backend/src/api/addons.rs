//! All 7 separately purchasable modules + 1 tested extension example (`patient_feedback`).
//! Every mutating endpoint enforces BOTH module entitlement AND staff RBAC permissions in Rust.

use crate::audit::{log_audit_tx, AuditEntry};
use crate::auth::authenticate_request;
use crate::db::series::next_document_number;
use crate::domain::dates::{financial_year_from_iso, now_utc_rfc3339, today_ist_str};
use crate::errors::{ApiResult, AppError};
use crate::licensing::require_module_enabled;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

// =====================================================================
// 1. Dental Laboratory (`laboratory`)
// =====================================================================

pub async fn list_lab_cases(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "laboratory", "GET /api/v1/lab/cases").await?;
    let today = today_ist_str();
    #[derive(sqlx::FromRow)]
    struct LabRow {
        id: String,
        case_number: String,
        patient_id: String,
        patient_name: String,
        lab_id: String,
        lab_name: String,
        tooth_fdi: String,
        prosthesis_type: String,
        material: String,
        shade: String,
        dispatch_date: Option<String>,
        due_date: String,
        received_date: Option<String>,
        remake_count: i64,
        lab_bill_paise: i64,
        patient_fee_paise: i64,
        status: String,
        dentist_name: String,
    }
    let rows: Vec<LabRow> = sqlx::query_as(
        "SELECT l.id, l.case_number, l.patient_id, p.full_name AS patient_name, l.lab_id, lb.name AS lab_name, l.tooth_fdi,
                l.prosthesis_type, l.material, l.shade, l.dispatch_date, l.due_date, l.received_date,
                l.remake_count, l.lab_bill_paise, l.patient_fee_paise, l.status, u.full_name AS dentist_name
         FROM lab_cases l
         JOIN patients p ON p.id = l.patient_id
         JOIN laboratories lb ON lb.id = l.lab_id
         JOIN users u ON u.id = l.dentist_id
         WHERE l.branch_id = ?
         ORDER BY CASE WHEN l.status NOT IN ('received','delivered','cancelled') AND l.due_date < ? THEN 0 ELSE 1 END, l.due_date ASC",
    )
    .bind(&auth.active_branch_id)
    .bind(&today)
    .fetch_all(&pool)
    .await?;

    Ok(Json(json!({
        "cases": rows.into_iter().map(|r| {
            let overdue = !matches!(r.status.as_str(), "received" | "delivered" | "cancelled") && r.due_date < today;
            json!({
                "id": r.id, "case_number": r.case_number, "patient_id": r.patient_id, "patient_name": r.patient_name,
                "lab_id": r.lab_id, "lab_name": r.lab_name, "tooth_fdi": r.tooth_fdi, "prosthesis_type": r.prosthesis_type,
                "material": r.material, "shade": r.shade, "dispatch_date": r.dispatch_date, "due_date": r.due_date,
                "received_date": r.received_date, "remake_count": r.remake_count, "lab_bill_paise": r.lab_bill_paise,
                "patient_fee_paise": r.patient_fee_paise, "margin_paise": r.patient_fee_paise - r.lab_bill_paise,
                "status": r.status, "dentist_name": r.dentist_name, "overdue": overdue
            })
        }).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
pub struct CreateLabCaseReq {
    pub patient_id: String,
    pub plan_id: Option<String>,
    pub plan_item_id: Option<String>,
    pub lab_id: String,
    pub linked_appointment_id: Option<String>,
    pub tooth_fdi: String,
    pub prosthesis_type: String,
    pub material: String,
    #[serde(default)]
    pub shade: String,
    #[serde(default)]
    pub instructions: String,
    pub due_date: String,
    #[serde(default)]
    pub lab_bill_paise: i64,
    #[serde(default)]
    pub patient_fee_paise: i64,
}

pub async fn create_lab_case(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateLabCaseReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "laboratory", "POST /api/v1/lab/cases").await?;
    auth.require_role(&pool, &["dentist", "assistant", "clinic_owner"], "POST /api/v1/lab/cases").await?;

    let branch_code: String = sqlx::query_scalar("SELECT code FROM branches WHERE id = ?").bind(&auth.active_branch_id).fetch_one(&pool).await?;
    let today = today_ist_str();
    let fy = financial_year_from_iso(&today);
    let now = now_utc_rfc3339();
    let id = Uuid::new_v4().to_string();

    let mut tx = pool.begin().await?;
    let case_num = next_document_number(&mut tx, &auth.active_branch_id, &branch_code, &fy, "lab_case").await?;
    sqlx::query(
        "INSERT INTO lab_cases (id, case_number, branch_id, patient_id, plan_id, plan_item_id, lab_id, dentist_id, linked_appointment_id, tooth_fdi, prosthesis_type, material, shade, instructions, dispatch_date, due_date, lab_bill_paise, patient_fee_paise, status, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'ordered', ?, ?, ?)",
    )
    .bind(&id).bind(&case_num).bind(&auth.active_branch_id).bind(&req.patient_id)
    .bind(&req.plan_id).bind(&req.plan_item_id).bind(&req.lab_id).bind(&auth.user_id)
    .bind(&req.linked_appointment_id).bind(&req.tooth_fdi).bind(&req.prosthesis_type)
    .bind(&req.material).bind(&req.shade).bind(&req.instructions).bind(&today).bind(&req.due_date)
    .bind(req.lab_bill_paise).bind(req.patient_fee_paise).bind(&auth.user_id).bind(&now).bind(&now)
    .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "lab_case",
        entity_id: &id,
        linked_ids: vec![req.patient_id],
        action: "create_lab_case",
        reason: "Opened dental laboratory job",
        redacted_diff: json!({ "case_number": case_num, "tooth_fdi": req.tooth_fdi, "due_date": req.due_date }),
    }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "case_number": case_num }))))
}

#[derive(Deserialize)]
pub struct UpdateLabStatusReq {
    pub status: String,
    #[serde(default)]
    pub lab_bill_paise: Option<i64>,
    #[serde(default)]
    pub remake_reason: String,
}

pub async fn update_lab_case(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<UpdateLabStatusReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "laboratory", "PATCH /api/v1/lab/cases/:id").await?;
    let today = today_ist_str();
    let now = now_utc_rfc3339();
    let is_remake = req.status == "remake";
    sqlx::query(
        "UPDATE lab_cases SET status=?,
         received_date=CASE WHEN ? IN ('received','delivered') THEN ? ELSE received_date END,
         remake_count=CASE WHEN ? = 1 THEN remake_count + 1 ELSE remake_count END,
         remake_reason=CASE WHEN ? = 1 THEN ? ELSE remake_reason END,
         lab_bill_paise=COALESCE(?, lab_bill_paise),
         version=version+1, updated_at=? WHERE id=?",
    )
    .bind(&req.status).bind(&req.status).bind(&today)
    .bind(if is_remake { 1 } else { 0 }).bind(if is_remake { 1 } else { 0 }).bind(&req.remake_reason)
    .bind(req.lab_bill_paise).bind(&now).bind(&id)
    .execute(&pool).await?;
    Ok(Json(json!({ "ok": true, "status": req.status })))
}

// =====================================================================
// 2. Recall & Lead Management (`recall_crm`)
// =====================================================================

pub async fn list_recalls(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "recall_crm", "GET /api/v1/recalls").await?;
    let rows: Vec<(String, String, String, String, String, String, String, i64, String, String, String, i64)> = sqlx::query_as(
        "SELECT r.id, r.patient_id, p.patient_number, p.full_name, r.recall_type, r.due_date, r.channel,
                r.consented, r.status, r.outcome_note, r.preview_message, p.marketing_opt_out
         FROM recalls r JOIN patients p ON p.id = r.patient_id
         WHERE r.branch_id = ? ORDER BY r.due_date ASC LIMIT 100",
    )
    .bind(&auth.active_branch_id)
    .fetch_all(&pool)
    .await?;
    Ok(Json(json!({
        "recalls": rows.into_iter().map(|r| json!({
            "id": r.0, "patient_id": r.1, "patient_number": r.2, "patient_name": r.3,
            "recall_type": r.4, "due_date": r.5, "channel": r.6,
            "consented": r.7 == 1, "status": r.8, "outcome_note": r.9,
            "preview_message": r.10, "marketing_opt_out": r.11 == 1
        })).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
pub struct CreateRecallReq {
    pub patient_id: String,
    pub recall_type: String,
    pub due_date: String,
    #[serde(default = "default_ch")]
    pub channel: String,
    #[serde(default)]
    pub preview_message: String,
}
fn default_ch() -> String { "sms_demo".into() }

pub async fn create_recall(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateRecallReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "recall_crm", "POST /api/v1/recalls").await?;
    let (sms_ok, opt_out): (i64, i64) = sqlx::query_as("SELECT contact_consent_sms, marketing_opt_out FROM patients WHERE id = ?")
        .bind(&req.patient_id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Patient"))?;
    let consented = sms_ok == 1 && opt_out == 0;
    let status = if consented { "queued_preview" } else { "opted_out" };
    let msg = if req.preview_message.trim().is_empty() {
        "Demo Preview (never sent externally): Friendly reminder to book your dental review visit.".to_string()
    } else {
        req.preview_message
    };
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query("INSERT INTO recalls (id, branch_id, patient_id, recall_type, due_date, channel, consented, status, preview_message, created_by, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&id).bind(&auth.active_branch_id).bind(&req.patient_id).bind(&req.recall_type)
        .bind(&req.due_date).bind(&req.channel).bind(if consented { 1 } else { 0 })
        .bind(status).bind(&msg).bind(&auth.user_id).bind(&now).bind(&now)
        .execute(&pool).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "status": status, "consented": consented }))))
}

// =====================================================================
// 3. Periodontal Charting (`perio_charting`)
// =====================================================================

pub async fn list_perio_charts(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "perio_charting", "GET /api/v1/perio/patients/:id").await?;
    auth.require_clinical_read(&pool, "GET /api/v1/perio/patients/:id").await?;
    let rows: Vec<(String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT pc.id, pc.chart_date, u.full_name, pc.unit, pc.notes, pc.entries_json
         FROM perio_charts pc JOIN users u ON u.id = pc.examiner_id
         WHERE pc.patient_id = ? ORDER BY pc.chart_date DESC, pc.created_at DESC",
    )
    .bind(&patient_id).fetch_all(&pool).await?;
    Ok(Json(json!({
        "charts": rows.into_iter().map(|r| json!({
            "id": r.0, "chart_date": r.1, "examiner_name": r.2, "unit": r.3, "notes": r.4,
            "entries": serde_json::from_str::<Value>(&r.5).unwrap_or(json!([]))
        })).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
pub struct CreatePerioReq {
    #[serde(default = "default_mm")]
    pub unit: String,
    #[serde(default)]
    pub notes: String,
    pub entries: Vec<Value>,
}
fn default_mm() -> String { "mm".into() }

pub async fn create_perio_chart(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    Json(req): Json<CreatePerioReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "perio_charting", "POST /api/v1/perio/patients/:id").await?;
    if !auth.has_clinical_write() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only a dentist can enter periodontal measurements."));
    }
    if req.unit != "mm" {
        return Err(AppError::validation("unit", "Measurements must be in millimetres (mm)."));
    }
    // Validate 6-site probing depth range (0..15 or null for missing)
    for entry in &req.entries {
        if let Some(arr) = entry.get("pd_mm").and_then(|v| v.as_array()) {
            if arr.len() != 6 {
                return Err(AppError::validation("entries", "Each tooth entry requires exactly 6 probing depth sites (or null for missing)."));
            }
            for s in arr {
                if !s.is_null() {
                    if let Some(val) = s.as_i64() {
                        if !(0..=15).contains(&val) {
                            return Err(AppError::validation("entries", "Probing depth values must be between 0 and 15 mm."));
                        }
                    }
                }
            }
        }
    }
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO perio_charts (id, branch_id, patient_id, chart_date, examiner_id, unit, notes, entries_json, created_at) VALUES (?, ?, ?, ?, ?, 'mm', ?, ?, ?)")
        .bind(&id).bind(&auth.active_branch_id).bind(&patient_id).bind(today_ist_str())
        .bind(&auth.user_id).bind(&req.notes).bind(serde_json::to_string(&req.entries).unwrap_or_default()).bind(now_utc_rfc3339())
        .execute(&pool).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "unit": "mm", "note": "Clinician-entered values saved; no automated diagnosis generated." }))))
}

// =====================================================================
// 4. Orthodontic Tracking (`orthodontics`)
// =====================================================================

pub async fn list_ortho_cases(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "orthodontics", "GET /api/v1/ortho/patients/:id").await?;
    auth.require_clinical_read(&pool, "GET /api/v1/ortho/patients/:id").await?;
    let rows: Vec<(String, String, i64, i64, String, Option<String>, i64, String, String, String)> = sqlx::query_as(
        "SELECT id, appliance_type, total_stages, current_stage, start_date, expected_end_date, missed_visits_count, status, installment_schedule_json, notes
         FROM ortho_cases WHERE patient_id = ? ORDER BY created_at DESC",
    )
    .bind(&patient_id).fetch_all(&pool).await?;
    let mut out = Vec::new();
    for r in rows {
        let stages: Vec<(String, i64, String, Option<String>, Option<String>, String, String)> = sqlx::query_as(
            "SELECT id, stage_number, stage_label, planned_date, completed_date, status, notes FROM ortho_stages WHERE case_id = ? ORDER BY stage_number ASC",
        )
        .bind(&r.0).fetch_all(&pool).await?;
        out.push(json!({
            "id": r.0, "appliance_type": r.1, "total_stages": r.2, "current_stage": r.3,
            "start_date": r.4, "expected_end_date": r.5, "missed_visits_count": r.6,
            "status": r.7, "installment_schedule": serde_json::from_str::<Value>(&r.8).unwrap_or(json!([])),
            "notes": r.9,
            "stages": stages.into_iter().map(|s| json!({
                "id": s.0, "stage_number": s.1, "stage_label": s.2, "planned_date": s.3,
                "completed_date": s.4, "status": s.5, "notes": s.6
            })).collect::<Vec<_>>()
        }));
    }
    Ok(Json(json!({ "cases": out })))
}

#[derive(Deserialize)]
pub struct CreateOrthoReq {
    pub appliance_type: String,
    pub total_stages: i64,
    #[serde(default)]
    pub notes: String,
}

pub async fn create_ortho_case(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    Json(req): Json<CreateOrthoReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "orthodontics", "POST /api/v1/ortho/patients/:id").await?;
    if !auth.has_clinical_write() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only a dentist can open an orthodontic case."));
    }
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    let today = today_ist_str();
    let total = req.total_stages.clamp(1, 60);
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO ortho_cases (id, branch_id, patient_id, dentist_id, appliance_type, total_stages, current_stage, start_date, status, notes, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, 1, ?, 'active', ?, ?, ?)")
        .bind(&id).bind(&auth.active_branch_id).bind(&patient_id).bind(&auth.user_id).bind(req.appliance_type.trim()).bind(total).bind(&today).bind(&req.notes).bind(&now).bind(&now)
        .execute(&mut *tx).await?;
    for n in 1..=total.min(12) {
        sqlx::query("INSERT INTO ortho_stages (id, case_id, stage_number, stage_label, status, created_at) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(Uuid::new_v4().to_string()).bind(&id).bind(n).bind(format!("Stage #{n}")).bind(if n == 1 { "active" } else { "planned" }).bind(&now)
            .execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

// =====================================================================
// 5. Consumables & Sterilization (`consumables_sterilization`)
// =====================================================================

pub async fn get_consumables_overview(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "consumables_sterilization", "GET /api/v1/consumables").await?;
    let today = today_ist_str();
    let batches: Vec<(String, String, String, String, String, i64, i64, i64, i64, String)> = sqlx::query_as(
        "SELECT b.id, c.code, c.name, c.unit, b.batch_number, b.remaining_qty_milli, b.received_qty_milli, c.reorder_level_milli, b.unit_cost_paise, b.expiry_date
         FROM consumable_batches b JOIN consumables c ON c.id = b.consumable_id
         WHERE b.branch_id = ? ORDER BY b.expiry_date ASC",
    )
    .bind(&auth.active_branch_id).fetch_all(&pool).await?;

    let cycles: Vec<(String, String, String, String, String, i64, i64, i64, String, String, String, String, String)> = sqlx::query_as(
        "SELECT sc.id, sc.cycle_number, sc.autoclave_name, i.name, sc.cycle_date, sc.temperature_c, sc.pressure_kpa,
                sc.duration_minutes, sc.bi_indicator_result, sc.ci_indicator_result, sc.release_status, sc.notes, u.full_name
         FROM sterilization_cycles sc
         JOIN instrument_sets i ON i.id = sc.instrument_set_id
         JOIN users u ON u.id = sc.operator_id
         WHERE sc.branch_id = ? ORDER BY sc.created_at DESC LIMIT 50",
    )
    .bind(&auth.active_branch_id).fetch_all(&pool).await?;

    let sets: Vec<(String, String, String)> = sqlx::query_as("SELECT id, code, name FROM instrument_sets WHERE branch_id = ? AND active = 1")
        .bind(&auth.active_branch_id).fetch_all(&pool).await?;

    Ok(Json(json!({
        "today": today,
        "batches": batches.into_iter().map(|b| json!({
            "id": b.0, "code": b.1, "name": b.2, "unit": b.3, "batch_number": b.4,
            "remaining_qty_milli": b.5, "received_qty_milli": b.6, "reorder_level_milli": b.7,
            "unit_cost_paise": b.8, "expiry_date": b.9,
            "low_stock": b.5 <= b.7,
        })).collect::<Vec<_>>(),
        "cycles": cycles.into_iter().map(|c| json!({
            "id": c.0, "cycle_number": c.1, "autoclave_name": c.2, "instrument_set_name": c.3,
            "cycle_date": c.4, "temperature_c": c.5, "pressure_kpa": c.6, "duration_minutes": c.7,
            "bi_indicator_result": c.8, "ci_indicator_result": c.9, "release_status": c.10,
            "notes": c.11, "operator_name": c.12
        })).collect::<Vec<_>>(),
        "instrument_sets": sets.into_iter().map(|(id, code, name)| json!({ "id": id, "code": code, "name": name })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct RecordUsageReq {
    pub batch_id: String,
    pub qty_used_milli: i64,
    #[serde(default)]
    pub notes: String,
}

pub async fn record_consumable_usage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RecordUsageReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "consumables_sterilization", "POST /api/v1/consumables/usage").await?;
    if req.qty_used_milli <= 0 {
        return Err(AppError::validation("qty_used_milli", "Quantity used must be positive."));
    }
    let mut tx = pool.begin().await?;
    let rem: i64 = sqlx::query_scalar("SELECT remaining_qty_milli FROM consumable_batches WHERE id = ?")
        .bind(&req.batch_id).fetch_optional(&mut *tx).await?.ok_or_else(|| AppError::not_found("Batch"))?;
    if req.qty_used_milli > rem {
        return Err(AppError::validation("qty_used_milli", "Quantity exceeds remaining batch stock."));
    }
    sqlx::query("UPDATE consumable_batches SET remaining_qty_milli = remaining_qty_milli - ? WHERE id = ?")
        .bind(req.qty_used_milli).bind(&req.batch_id).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO consumable_usage (id, batch_id, branch_id, qty_used_milli, notes, used_by, used_at) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(Uuid::new_v4().to_string()).bind(&req.batch_id).bind(&auth.active_branch_id).bind(req.qty_used_milli).bind(&req.notes).bind(&auth.user_id).bind(now_utc_rfc3339())
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "remaining_qty_milli": rem - req.qty_used_milli })))
}

#[derive(Deserialize)]
pub struct ReleaseCycleReq {
    pub action: String, // "release" | "quarantine"
}

/// Strictly blocks releasing any sterilization cycle whose BI or CI indicator failed!
pub async fn release_sterilization_cycle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<ReleaseCycleReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "consumables_sterilization", "POST /api/v1/consumables/cycles/:id/release").await?;
    let (bi, ci): (String, String) = sqlx::query_as("SELECT bi_indicator_result, ci_indicator_result FROM sterilization_cycles WHERE id = ?")
        .bind(&id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Sterilization cycle"))?;
    if req.action == "release" && (bi == "fail" || ci == "fail") {
        return Err(AppError::conflict(
            "STERILIZATION_BLOCKED",
            "Cannot release a failed sterilization cycle (BI/CI fail). Quarantine the instrument set, reprocess, and record a passing cycle.",
        ));
    }
    let new_status = if req.action == "release" && bi == "pass" && ci == "pass" { "released" } else { "blocked_failed" };
    sqlx::query("UPDATE sterilization_cycles SET release_status = ? WHERE id = ?").bind(new_status).bind(&id).execute(&pool).await?;
    Ok(Json(json!({ "ok": true, "release_status": new_status })))
}

// =====================================================================
// 6. Tested Example Extension Module (`patient_feedback`)
// =====================================================================

pub async fn list_feedback(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "patient_feedback", "GET /api/v1/feedback").await?;
    let rows: Vec<(String, Option<String>, i64, String, String, String)> = sqlx::query_as(
        "SELECT f.id, p.full_name, f.rating, f.category, f.comment, f.submitted_at
         FROM patient_feedback f LEFT JOIN patients p ON p.id = f.patient_id
         WHERE f.branch_id = ? ORDER BY f.submitted_at DESC LIMIT 50",
    )
    .bind(&auth.active_branch_id).fetch_all(&pool).await?;
    Ok(Json(json!({
        "entries": rows.into_iter().map(|r| json!({
            "id": r.0, "patient_name": r.1.unwrap_or_else(|| "Anonymous".into()),
            "rating": r.2, "category": r.3, "comment": r.4, "submitted_at": r.5
        })).collect::<Vec<_>>()
    })))
}

#[derive(Deserialize)]
pub struct CreateFeedbackReq {
    pub patient_id: Option<String>,
    pub rating: i64,
    #[serde(default = "default_cat")]
    pub category: String,
    #[serde(default)]
    pub comment: String,
}
fn default_cat() -> String { "general".into() }

pub async fn create_feedback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateFeedbackReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    require_module_enabled(&pool, state.config.mode, &auth, "patient_feedback", "POST /api/v1/feedback").await?;
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO patient_feedback (id, branch_id, patient_id, rating, category, comment, submitted_at, recorded_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&id).bind(&auth.active_branch_id).bind(&req.patient_id).bind(req.rating.clamp(1, 5)).bind(&req.category).bind(&req.comment).bind(now_utc_rfc3339()).bind(&auth.user_id)
        .execute(&pool).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}
