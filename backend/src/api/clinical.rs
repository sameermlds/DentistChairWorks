use crate::audit::{log_audit_tx, AuditEntry};
use crate::auth::{authenticate_request, sha256_hex};
use crate::domain::dates::{now_utc_rfc3339, today_ist_str};
use crate::domain::fdi::{validate_surfaces, validate_tooth_spec};
use crate::errors::{ApiResult, AppError};
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

pub const ATTESTATION_LABEL: &str =
    "In-app practitioner attestation (not a certified digital signature under IT Act)";

pub async fn get_clinical_chart(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    auth.require_clinical_read(&pool, "GET /api/v1/clinical/patients/:id/chart").await?;

    let p_branch: String = sqlx::query_scalar("SELECT primary_branch_id FROM patients WHERE id = ?")
        .bind(&patient_id)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| AppError::not_found("Patient"))?;
    auth.require_branch(&pool, &p_branch, "GET /api/v1/clinical/patients/:id/chart").await?;

    let mh: Option<(
        String, String, String, String, String, String, String, String, String, String, Option<String>, Option<String>, i64,
    )> = sqlx::query_as(
        "SELECT id, allergies_status, allergies_detail, medications_status, medications_detail,
                conditions_status, conditions_detail, alerts_text, dental_history, recorded_date,
                confirmed_by, confirmed_at, version
         FROM medical_histories WHERE patient_id = ? ORDER BY updated_at DESC LIMIT 1",
    )
    .bind(&patient_id)
    .fetch_optional(&pool)
    .await?;

    let findings: Vec<(
        String, String, String, String, String, String, String, String, String, Option<String>, Option<String>, String, String,
    )> = sqlx::query_as(
        "SELECT tf.id, tf.tooth_fdi, tf.surfaces, tf.category, tf.condition_code, tf.condition_label,
                tf.severity, tf.notes, tf.recorded_date, tf.linked_plan_item_id, tf.linked_note_id,
                u.full_name, tf.created_at
         FROM tooth_findings tf JOIN users u ON u.id = tf.recorded_by
         WHERE tf.patient_id = ? AND tf.superseded_by_id IS NULL
         ORDER BY tf.recorded_date DESC, tf.created_at DESC",
    )
    .bind(&patient_id)
    .fetch_all(&pool)
    .await?;

    #[derive(sqlx::FromRow)]
    struct NoteRow {
        id: String, note_type: String, parent_note_id: Option<String>, addendum_reason: String, visit_date: String,
        presenting_concern: String, examination: String, findings_text: String, diagnosis_text: String,
        procedure_notes: String, review_instructions: String, teeth_involved: String, author_name: String,
        status: String, signed_at: Option<String>, attestation_text: String, content_hash: String,
        signed_by_name: String, version: i64, created_at: String,
    }
    let notes: Vec<NoteRow> = sqlx::query_as(
        "SELECT n.id, n.note_type, n.parent_note_id, n.addendum_reason, n.visit_date,
                n.presenting_concern, n.examination, n.findings_text, n.diagnosis_text,
                n.procedure_notes, n.review_instructions, n.teeth_involved,
                u.full_name AS author_name, n.status, n.signed_at, n.attestation_text, n.content_hash,
                COALESCE(su.full_name, '') AS signed_by_name, n.version, n.created_at
         FROM clinical_notes n
         JOIN users u ON u.id = n.author_id
         LEFT JOIN users su ON su.id = n.signed_by
         WHERE n.patient_id = ?
         ORDER BY n.visit_date DESC, n.created_at DESC",
    )
    .bind(&patient_id)
    .fetch_all(&pool)
    .await?;

    Ok(Json(json!({
        "medical_history": mh.map(|m| json!({
            "id": m.0, "allergies_status": m.1, "allergies_detail": m.2,
            "medications_status": m.3, "medications_detail": m.4,
            "conditions_status": m.5, "conditions_detail": m.6,
            "alerts_text": m.7, "dental_history": m.8, "recorded_date": m.9,
            "confirmed_by": m.10, "confirmed_at": m.11, "version": m.12
        })),
        "findings": findings.into_iter().map(|f| json!({
            "id": f.0, "tooth_fdi": f.1, "surfaces": f.2, "category": f.3,
            "condition_code": f.4, "condition_label": f.5, "severity": f.6,
            "notes": f.7, "recorded_date": f.8, "linked_plan_item_id": f.9,
            "linked_note_id": f.10, "recorded_by_name": f.11, "created_at": f.12
        })).collect::<Vec<_>>(),
        "notes": notes.into_iter().map(|n| json!({
            "id": n.id, "note_type": n.note_type, "parent_note_id": n.parent_note_id, "addendum_reason": n.addendum_reason,
            "visit_date": n.visit_date, "presenting_concern": n.presenting_concern, "examination": n.examination,
            "findings_text": n.findings_text, "diagnosis_text": n.diagnosis_text, "procedure_notes": n.procedure_notes,
            "review_instructions": n.review_instructions, "teeth_involved": n.teeth_involved, "author_name": n.author_name,
            "status": n.status, "signed_at": n.signed_at, "attestation_text": n.attestation_text,
            "content_hash": n.content_hash, "signed_by_name": n.signed_by_name, "version": n.version, "created_at": n.created_at
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct UpdateMedicalHistoryReq {
    pub allergies_status: String,
    #[serde(default)]
    pub allergies_detail: String,
    pub medications_status: String,
    #[serde(default)]
    pub medications_detail: String,
    pub conditions_status: String,
    #[serde(default)]
    pub conditions_detail: String,
    #[serde(default)]
    pub alerts_text: String,
    #[serde(default)]
    pub dental_history: String,
    #[serde(default)]
    pub confirm_now: bool,
}

pub async fn update_medical_history(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    Json(req): Json<UpdateMedicalHistoryReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_clinical_read(&pool, "PUT /api/v1/clinical/patients/:id/medical-history").await?;
    let now = now_utc_rfc3339();
    let today = today_ist_str();
    let has_alert = req.allergies_status == "present" || !req.alerts_text.trim().is_empty();

    let mut tx = pool.begin().await?;
    let existing: Option<String> = sqlx::query_scalar("SELECT id FROM medical_histories WHERE patient_id = ? LIMIT 1")
        .bind(&patient_id).fetch_optional(&mut *tx).await?;
    let mh_id = match existing {
        Some(id) => {
            sqlx::query(
                "UPDATE medical_histories SET allergies_status=?, allergies_detail=?, medications_status=?, medications_detail=?,
                 conditions_status=?, conditions_detail=?, alerts_text=?, dental_history=?, recorded_date=?,
                 confirmed_by=CASE WHEN ? = 1 THEN ? ELSE confirmed_by END,
                 confirmed_at=CASE WHEN ? = 1 THEN ? ELSE confirmed_at END,
                 recorded_by=?, version=version+1, updated_at=? WHERE id=?",
            )
            .bind(&req.allergies_status).bind(&req.allergies_detail)
            .bind(&req.medications_status).bind(&req.medications_detail)
            .bind(&req.conditions_status).bind(&req.conditions_detail)
            .bind(&req.alerts_text).bind(&req.dental_history).bind(&today)
            .bind(if req.confirm_now { 1 } else { 0 }).bind(&auth.user_id)
            .bind(if req.confirm_now { 1 } else { 0 }).bind(&now)
            .bind(&auth.user_id).bind(&now).bind(&id)
            .execute(&mut *tx).await?;
            id
        }
        None => {
            let id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO medical_histories (id, patient_id, allergies_status, allergies_detail, medications_status, medications_detail,
                 conditions_status, conditions_detail, alerts_text, dental_history, recorded_date, confirmed_by, confirmed_at, recorded_by, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&id).bind(&patient_id)
            .bind(&req.allergies_status).bind(&req.allergies_detail)
            .bind(&req.medications_status).bind(&req.medications_detail)
            .bind(&req.conditions_status).bind(&req.conditions_detail)
            .bind(&req.alerts_text).bind(&req.dental_history).bind(&today)
            .bind(if req.confirm_now { Some(&auth.user_id) } else { None })
            .bind(if req.confirm_now { Some(&now) } else { None })
            .bind(&auth.user_id).bind(&now).bind(&now)
            .execute(&mut *tx).await?;
            id
        }
    };
    sqlx::query("UPDATE patients SET has_medical_alert = ?, updated_at = ? WHERE id = ?")
        .bind(if has_alert { 1 } else { 0 }).bind(&now).bind(&patient_id).execute(&mut *tx).await?;
    // NO clinical text stored in general audit log!
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "medical_history",
        entity_id: &mh_id,
        linked_ids: vec![patient_id],
        action: if req.confirm_now { "confirm_medical_history" } else { "update_medical_history" },
        reason: "Updated medical/dental history status flags",
        redacted_diff: json!({
            "allergies_status": req.allergies_status,
            "medications_status": req.medications_status,
            "conditions_status": req.conditions_status,
            "has_alert": has_alert
        }),
    }).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "id": mh_id, "has_medical_alert": has_alert })))
}

#[derive(Deserialize)]
pub struct CreateFindingReq {
    pub appointment_id: Option<String>,
    pub tooth_fdi: String,
    #[serde(default = "default_whole")]
    pub surfaces: String,
    pub category: String, // existing, finding, proposed, completed, watch, missing
    pub condition_code: String,
    pub condition_label: String,
    #[serde(default)]
    pub severity: String,
    #[serde(default)]
    pub notes: String,
}
fn default_whole() -> String { "WHOLE".into() }

pub async fn create_tooth_finding(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    Json(req): Json<CreateFindingReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_clinical_read(&pool, "POST /api/v1/clinical/patients/:id/findings").await?;
    if !auth.has_clinical_write() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only a dentist can record tooth findings."));
    }

    let norm_tooth = validate_tooth_spec(&req.tooth_fdi)
        .map_err(|e| AppError::validation("tooth_fdi", e))?;
    let norm_surf = validate_surfaces(&norm_tooth, &req.surfaces)
        .map_err(|e| AppError::validation("surfaces", e))?;
    if req.condition_label.trim().is_empty() {
        return Err(AppError::validation("condition_label", "Describe the clinician-entered finding."));
    }

    let id = Uuid::new_v4().to_string();
    let today = today_ist_str();
    let now = now_utc_rfc3339();
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO tooth_findings (id, patient_id, branch_id, appointment_id, tooth_fdi, surfaces, category, condition_code, condition_label, severity, notes, recorded_date, recorded_by, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id).bind(&patient_id).bind(&auth.active_branch_id).bind(&req.appointment_id)
    .bind(&norm_tooth).bind(&norm_surf).bind(&req.category).bind(&req.condition_code)
    .bind(req.condition_label.trim()).bind(&req.severity).bind(req.notes.trim())
    .bind(&today).bind(&auth.user_id).bind(&now)
    .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "tooth_finding",
        entity_id: &id,
        linked_ids: vec![patient_id],
        action: "record_finding",
        reason: "Clinician-entered odontogram finding",
        redacted_diff: json!({ "tooth_fdi": norm_tooth, "surfaces": norm_surf, "category": req.category }),
    }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "tooth_fdi": norm_tooth, "surfaces": norm_surf }))))
}

#[derive(Deserialize)]
pub struct CreateNoteReq {
    pub appointment_id: Option<String>,
    #[serde(default = "default_note_type")]
    pub note_type: String,
    #[serde(default)]
    pub presenting_concern: String,
    #[serde(default)]
    pub examination: String,
    #[serde(default)]
    pub findings_text: String,
    #[serde(default)]
    pub diagnosis_text: String,
    #[serde(default)]
    pub procedure_notes: String,
    #[serde(default)]
    pub review_instructions: String,
    #[serde(default = "default_none")]
    pub teeth_involved: String,
    #[serde(default)]
    pub sign_immediately: bool,
    pub linked_plan_item_id: Option<String>,
}
fn default_note_type() -> String { "progress".into() }
fn default_none() -> String { "NONE".into() }

pub async fn create_clinical_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    Json(req): Json<CreateNoteReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_clinical_read(&pool, "POST /api/v1/clinical/patients/:id/notes").await?;
    if !auth.has_clinical_write() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only a dentist can author clinical notes."));
    }
    if req.sign_immediately {
        auth.require_signing(&pool, "POST /api/v1/clinical/patients/:id/notes (sign)").await?;
    }
    let norm_teeth = validate_tooth_spec(&req.teeth_involved)
        .map_err(|e| AppError::validation("teeth_involved", e))?;
    let id = Uuid::new_v4().to_string();
    let today = today_ist_str();
    let now = now_utc_rfc3339();
    let status = if req.sign_immediately { "signed" } else { "draft" };
    let hash = if req.sign_immediately {
        sha256_hex(&format!("{}|{}|{}|{}|{}|{}", patient_id, req.diagnosis_text, req.procedure_notes, norm_teeth, auth.user_id, now))
    } else {
        String::new()
    };

    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO clinical_notes (id, patient_id, branch_id, appointment_id, note_type, visit_date, presenting_concern, examination, findings_text, diagnosis_text, procedure_notes, review_instructions, teeth_involved, author_id, status, signed_by, signed_at, attestation_text, content_hash, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id).bind(&patient_id).bind(&auth.active_branch_id).bind(&req.appointment_id)
    .bind(&req.note_type).bind(&today).bind(&req.presenting_concern).bind(&req.examination)
    .bind(&req.findings_text).bind(&req.diagnosis_text).bind(&req.procedure_notes)
    .bind(&req.review_instructions).bind(&norm_teeth).bind(&auth.user_id).bind(status)
    .bind(if req.sign_immediately { Some(&auth.user_id) } else { None })
    .bind(if req.sign_immediately { Some(&now) } else { None })
    .bind(if req.sign_immediately { ATTESTATION_LABEL } else { "" })
    .bind(&hash).bind(&now).bind(&now)
    .execute(&mut *tx).await?;

    if let Some(ref pi_id) = req.linked_plan_item_id {
        if req.sign_immediately {
            sqlx::query(
                "UPDATE treatment_plan_items SET work_status = 'completed', completed_at = ?, completed_by = ?, completed_note_id = ?, updated_at = ? WHERE id = ?",
            )
            .bind(&now).bind(&auth.user_id).bind(&id).bind(&now).bind(pi_id)
            .execute(&mut *tx).await?;
        }
    }

    // NEVER put clinical text in audit_events!
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "clinical_note",
        entity_id: &id,
        linked_ids: vec![patient_id],
        action: if req.sign_immediately { "sign_note" } else { "save_draft_note" },
        reason: if req.sign_immediately { "Practitioner signed clinical note" } else { "Saved unsigned draft" },
        redacted_diff: json!({ "note_type": req.note_type, "teeth_involved": norm_teeth, "status": status, "content_hash": hash }),
    }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "status": status, "content_hash": hash, "attestation_text": if req.sign_immediately { ATTESTATION_LABEL } else { "" } }))))
}

pub async fn sign_clinical_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(note_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_signing(&pool, "POST /api/v1/clinical/notes/:id/sign").await?;
    let row: (String, String, String, String, String) = sqlx::query_as(
        "SELECT patient_id, diagnosis_text, procedure_notes, teeth_involved, status FROM clinical_notes WHERE id = ?",
    )
    .bind(&note_id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Clinical note"))?;
    if row.4 == "signed" {
        return Err(AppError::conflict("SIGNED_IMMUTABLE", "This clinical note is already signed."));
    }
    let now = now_utc_rfc3339();
    let hash = sha256_hex(&format!("{}|{}|{}|{}|{}|{}", row.0, row.1, row.2, row.3, auth.user_id, now));
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE clinical_notes SET status='signed', signed_by=?, signed_at=?, attestation_text=?, content_hash=?, version=version+1, updated_at=? WHERE id=? AND status='draft'",
    )
    .bind(&auth.user_id).bind(&now).bind(ATTESTATION_LABEL).bind(&hash).bind(&now).bind(&note_id)
    .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "clinical_note",
        entity_id: &note_id,
        linked_ids: vec![row.0],
        action: "sign_note",
        reason: "Draft note signed by practitioner",
        redacted_diff: json!({ "content_hash": hash }),
    }).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "status": "signed", "content_hash": hash, "attestation_text": ATTESTATION_LABEL })))
}

#[derive(Deserialize)]
pub struct UpdateNoteReq {
    pub procedure_notes: String,
    #[serde(default)]
    pub diagnosis_text: String,
}

/// Explicitly attempts update; DB trigger + handler refuse editing signed notes!
pub async fn update_clinical_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(note_id): Path<String>,
    Json(req): Json<UpdateNoteReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_clinical_read(&pool, "PUT /api/v1/clinical/notes/:id").await?;
    if !auth.has_clinical_write() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only a dentist can edit draft clinical notes."));
    }
    let res = sqlx::query("UPDATE clinical_notes SET procedure_notes=?, diagnosis_text=?, updated_at=? WHERE id=?")
        .bind(&req.procedure_notes)
        .bind(&req.diagnosis_text)
        .bind(now_utc_rfc3339())
        .bind(&note_id)
        .execute(&pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found("Clinical note"));
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct AddendumReq {
    pub addendum_reason: String,
    pub procedure_notes: String,
}

pub async fn add_signed_addendum(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(parent_note_id): Path<String>,
    Json(req): Json<AddendumReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_signing(&pool, "POST /api/v1/clinical/notes/:id/addendum").await?;
    if req.addendum_reason.trim().len() < 3 || req.procedure_notes.trim().is_empty() {
        return Err(AppError::validation("addendum_reason", "Provide both correction reason and addendum text."));
    }
    let parent: (String, String, String, String) = sqlx::query_as(
        "SELECT patient_id, branch_id, teeth_involved, status FROM clinical_notes WHERE id = ?",
    )
    .bind(&parent_note_id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Original note"))?;
    if parent.3 != "signed" {
        return Err(AppError::validation("parent_note_id", "Only signed notes require an addendum; edit the draft directly."));
    }
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    let today = today_ist_str();
    let hash = sha256_hex(&format!("{}|{}|{}|{}|{}", parent_note_id, req.addendum_reason, req.procedure_notes, auth.user_id, now));
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO clinical_notes (id, patient_id, branch_id, note_type, parent_note_id, addendum_reason, visit_date, procedure_notes, teeth_involved, author_id, status, signed_by, signed_at, attestation_text, content_hash, created_at, updated_at)
         VALUES (?, ?, ?, 'addendum', ?, ?, ?, ?, ?, ?, 'signed', ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id).bind(&parent.0).bind(&parent.1).bind(&parent_note_id)
    .bind(req.addendum_reason.trim()).bind(&today).bind(req.procedure_notes.trim())
    .bind(&parent.2).bind(&auth.user_id).bind(&auth.user_id).bind(&now)
    .bind(ATTESTATION_LABEL).bind(&hash).bind(&now).bind(&now)
    .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: Some(&parent.1),
        entity_type: "clinical_note",
        entity_id: &id,
        linked_ids: vec![parent_note_id.clone(), parent.0],
        action: "signed_addendum",
        reason: "Added linked signed addendum (original preserved)",
        redacted_diff: json!({ "parent_note_id": parent_note_id, "teeth_involved": parent.2, "content_hash": hash }),
    }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "parent_note_id": parent_note_id, "status": "signed", "content_hash": hash }))))
}
