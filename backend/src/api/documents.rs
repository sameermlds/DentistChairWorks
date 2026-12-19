use crate::api::clinical::ATTESTATION_LABEL;
use crate::audit::{log_audit_tx, AuditEntry};
use crate::auth::{authenticate_request, sha256_hex};
use crate::backup::sha256_bytes;
use crate::db::series::next_document_number;
use crate::domain::dates::{financial_year_from_iso, now_utc_rfc3339, today_ist_str};
use crate::errors::{ApiResult, AppError};
use crate::state::AppState;
use axum::extract::{Multipart, Path, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use uuid::Uuid;

const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024; // 10 MB

pub async fn list_patient_documents(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    auth.require_clinical_read(&pool, "GET /api/v1/documents/patients/:id").await?;

    let files: Vec<(String, String, String, String, String, i64, String, String, i64, String, String)> = sqlx::query_as(
        "SELECT d.id, d.tooth_fdi, d.category, d.original_filename, d.mime_type, d.size_bytes,
                d.sha256_hash, d.description, d.is_demo_synthetic, u.full_name, d.uploaded_at
         FROM documents d JOIN users u ON u.id = d.uploaded_by
         WHERE d.patient_id = ? AND d.archived_at IS NULL ORDER BY d.uploaded_at DESC",
    )
    .bind(&patient_id)
    .fetch_all(&pool)
    .await?;

    let cdocs: Vec<(String, String, String, String, String, String, String, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT id, doc_number, doc_type, title, body_text, items_json, author_name_snapshot, author_reg_snapshot, status, signed_at, created_at
         FROM clinical_documents WHERE patient_id = ? ORDER BY created_at DESC",
    )
    .bind(&patient_id)
    .fetch_all(&pool)
    .await?;

    Ok(Json(json!({
        "attachments": files.into_iter().map(|f| json!({
            "id": f.0, "tooth_fdi": f.1, "category": f.2, "original_filename": f.3,
            "mime_type": f.4, "size_bytes": f.5, "sha256_hash": f.6, "description": f.7,
            "is_demo_synthetic": f.8 == 1, "uploaded_by_name": f.9, "uploaded_at": f.10
        })).collect::<Vec<_>>(),
        "clinical_documents": cdocs.into_iter().map(|d| json!({
            "id": d.0, "doc_number": d.1, "doc_type": d.2, "title": d.3, "body_text": d.4,
            "items": serde_json::from_str::<Value>(&d.5).unwrap_or(json!([])),
            "author_name": d.6, "author_reg": d.7, "status": d.8, "signed_at": d.9, "created_at": d.10
        })).collect::<Vec<_>>(),
    })))
}

pub async fn upload_attachment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    mut multipart: Multipart,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_clinical_read(&pool, "POST /api/v1/documents/patients/:id/upload").await?;

    let mut category = "other".to_string();
    let mut tooth_fdi = String::new();
    let mut description = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut orig_name = "upload.bin".to_string();
    let mut mime = "application/octet-stream".to_string();

    while let Some(field) = multipart.next_field().await.map_err(|_| AppError::validation("file", "Invalid multipart upload."))? {
        let fname = field.name().unwrap_or("").to_string();
        match fname.as_str() {
            "category" => category = field.text().await.unwrap_or_default(),
            "tooth_fdi" => tooth_fdi = field.text().await.unwrap_or_default(),
            "description" => description = field.text().await.unwrap_or_default(),
            "file" => {
                if let Some(n) = field.file_name() {
                    orig_name = n.replace(['/', '\\'], "_");
                }
                if let Some(ct) = field.content_type() {
                    mime = ct.to_string();
                }
                let data = field.bytes().await.map_err(|_| AppError::validation("file", "Failed to read uploaded file."))?;
                if data.len() > MAX_UPLOAD_BYTES {
                    return Err(AppError::validation("file", "File exceeds 10 MB limit."));
                }
                file_bytes = Some(data.to_vec());
            }
            _ => {}
        }
    }

    let bytes = file_bytes.ok_or_else(|| AppError::validation("file", "Attach a file to upload."))?;
    let allowed_mimes = ["image/png", "image/jpeg", "image/webp", "image/svg+xml", "application/pdf", "text/plain"];
    if !allowed_mimes.contains(&mime.as_str()) {
        return Err(AppError::validation("file", format!("Unsupported file type '{mime}'. Allowed: PNG, JPEG, WebP, SVG, PDF.")));
    }

    let cat = if ["photo", "xray", "pdf", "consent_scan", "other"].contains(&category.as_str()) {
        category
    } else {
        "other".to_string()
    };
    let hash = sha256_bytes(&bytes);
    let doc_id = Uuid::new_v4().to_string();
    let ext = std::path::Path::new(&orig_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin");
    let stored = format!("{doc_id}.{ext}");
    fs::create_dir_all(&state.config.attachments_dir).map_err(|e| AppError::internal(&e.to_string()))?;
    fs::write(state.config.attachments_dir.join(&stored), &bytes).map_err(|e| AppError::internal(&e.to_string()))?;

    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO documents (id, patient_id, branch_id, tooth_fdi, category, original_filename, stored_filename, mime_type, size_bytes, sha256_hash, description, is_demo_synthetic, uploaded_by, uploaded_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?)",
    )
    .bind(&doc_id).bind(&patient_id).bind(&auth.active_branch_id).bind(&tooth_fdi).bind(&cat)
    .bind(&orig_name).bind(&stored).bind(&mime).bind(bytes.len() as i64).bind(&hash).bind(&description)
    .bind(&auth.user_id).bind(now_utc_rfc3339())
    .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "document",
        entity_id: &doc_id,
        linked_ids: vec![patient_id],
        action: "upload_attachment",
        reason: "Uploaded protected clinical file",
        redacted_diff: json!({ "category": cat, "size_bytes": bytes.len(), "sha256_hash": hash }),
    }).await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(json!({ "id": doc_id, "sha256_hash": hash, "size_bytes": bytes.len() }))))
}

pub async fn download_attachment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(doc_id): Path<String>,
) -> ApiResult<Response> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    // Receptionists and billing are strictly denied and logged!
    auth.require_clinical_read(&pool, "GET /api/v1/documents/:id/download").await?;

    let row: (String, String, String, String, String) = sqlx::query_as(
        "SELECT branch_id, patient_id, original_filename, stored_filename, mime_type FROM documents WHERE id = ? AND archived_at IS NULL",
    )
    .bind(&doc_id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Document"))?;
    auth.require_branch(&pool, &row.0, "GET /api/v1/documents/:id/download").await?;

    let path = state.config.attachments_dir.join(&row.3);
    let bytes = fs::read(&path).map_err(|_| AppError::not_found("Stored attachment file"))?;

    let mut tx = pool.begin().await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: Some(&row.0),
        entity_type: "document",
        entity_id: &doc_id,
        linked_ids: vec![row.1],
        action: "download_attachment",
        reason: "Authorized download of protected file",
        redacted_diff: json!({}),
    }).await?;
    tx.commit().await?;

    let resp = Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, row.4)
        .header(CONTENT_DISPOSITION, format!("inline; filename=\"{}\"", row.2.replace('"', "")))
        .header("x-content-type-options", "nosniff")
        .body(axum::body::Body::from(bytes))
        .map_err(|e| AppError::internal(&e.to_string()))?;
    Ok(resp)
}

#[derive(Deserialize)]
pub struct CreateClinicalDocReq {
    pub doc_type: String, // prescription, referral, visit_summary
    pub title: String,
    #[serde(default)]
    pub body_text: String,
    #[serde(default)]
    pub items: Value,
    #[serde(default)]
    pub sign_now: bool,
    pub appointment_id: Option<String>,
}

pub async fn create_clinical_doc(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(patient_id): Path<String>,
    Json(req): Json<CreateClinicalDocReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    if !auth.has_clinical_write() {
        return Err(AppError::forbidden("CLINICAL_ACCESS_DENIED", "Only a practitioner can author prescriptions, referrals, or visit summaries."));
    }
    if req.sign_now {
        auth.require_signing(&pool, "POST /api/v1/documents/patients/:id/clinical-doc").await?;
    }
    let dt = match req.doc_type.as_str() {
        "prescription" => "prescription",
        "referral" => "referral",
        _ => "summary",
    };
    let branch_code: String = sqlx::query_scalar("SELECT code FROM branches WHERE id = ?")
        .bind(&auth.active_branch_id).fetch_one(&pool).await?;
    let today = today_ist_str();
    let fy = financial_year_from_iso(&today);
    let now = now_utc_rfc3339();
    let id = Uuid::new_v4().to_string();
    let items_str = serde_json::to_string(&req.items).unwrap_or_else(|_| "[]".to_string());
    let status = if req.sign_now { "signed" } else { "draft" };
    let hash = if req.sign_now {
        sha256_hex(&format!("{}|{}|{}|{}|{}", patient_id, req.title, req.body_text, auth.user_id, now))
    } else {
        String::new()
    };

    let mut tx = pool.begin().await?;
    let doc_number = next_document_number(&mut tx, &auth.active_branch_id, &branch_code, &fy, dt).await?;
    sqlx::query(
        "INSERT INTO clinical_documents (id, doc_number, patient_id, branch_id, appointment_id, doc_type, title, body_text, items_json, author_id, author_name_snapshot, author_reg_snapshot, status, signed_by, signed_at, attestation_text, content_hash, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id).bind(&doc_number).bind(&patient_id).bind(&auth.active_branch_id).bind(&req.appointment_id)
    .bind(&req.doc_type).bind(req.title.trim()).bind(&req.body_text).bind(&items_str)
    .bind(&auth.user_id).bind(&auth.full_name).bind(&auth.registration_number)
    .bind(status)
    .bind(if req.sign_now { Some(&auth.user_id) } else { None })
    .bind(if req.sign_now { Some(&now) } else { None })
    .bind(if req.sign_now { ATTESTATION_LABEL } else { "" })
    .bind(&hash).bind(&now).bind(&now)
    .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "clinical_document",
        entity_id: &id,
        linked_ids: vec![patient_id],
        action: if req.sign_now { "sign_document" } else { "draft_document" },
        reason: "Practitioner-authored clinical document",
        redacted_diff: json!({ "doc_number": doc_number, "doc_type": req.doc_type, "status": status }),
    }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "doc_number": doc_number, "status": status }))))
}

pub async fn sign_clinical_doc(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(doc_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_signing(&pool, "POST /api/v1/documents/clinical/:id/sign").await?;
    let row: (String, String, String, String) = sqlx::query_as("SELECT patient_id, title, body_text, status FROM clinical_documents WHERE id = ?")
        .bind(&doc_id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Clinical document"))?;
    if row.3 == "signed" {
        return Err(AppError::conflict("SIGNED_IMMUTABLE", "Document is already signed."));
    }
    let now = now_utc_rfc3339();
    let hash = sha256_hex(&format!("{}|{}|{}|{}|{}", row.0, row.1, row.2, auth.user_id, now));
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE clinical_documents SET status='signed', signed_by=?, signed_at=?, attestation_text=?, content_hash=?, updated_at=? WHERE id=? AND status='draft'")
        .bind(&auth.user_id).bind(&now).bind(ATTESTATION_LABEL).bind(&hash).bind(&now).bind(&doc_id)
        .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: None,
        entity_type: "clinical_document",
        entity_id: &doc_id,
        linked_ids: vec![row.0],
        action: "sign_document",
        reason: "Signed clinical document",
        redacted_diff: json!({ "content_hash": hash }),
    }).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "status": "signed", "content_hash": hash })))
}
