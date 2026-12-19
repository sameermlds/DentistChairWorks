use crate::audit::{log_audit_tx, AuditEntry};
use crate::auth::{authenticate_request, extract_idempotency_key, sha256_hex};
use crate::db::series::next_document_number;
use crate::domain::dates::{financial_year_from_iso, now_utc_rfc3339, today_ist_str};
use crate::domain::money::{allocate_discount_paise, compute_tax_line, line_gross_paise, round_to_rupee};
use crate::errors::{ApiResult, AppError};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct BillingListQuery {
    pub patient_id: Option<String>,
    pub status: Option<String>,
}

pub async fn get_billing_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<BillingListQuery>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    if !auth.has_billing_read() {
        return Err(AppError::forbidden("PERMISSION_DENIED", "Your role cannot view billing ledgers."));
    }

    let pid_filter = q.patient_id.unwrap_or_default();
    #[derive(sqlx::FromRow)]
    struct InvRow {
        id: String, invoice_number: String, patient_id: String, patient_number: String, patient_name: String,
        doc_type: String, invoice_date: String, subtotal_paise: i64, discount_paise: i64, taxable_paise: i64,
        exempt_paise: i64, cgst_paise: i64, sgst_paise: i64, igst_paise: i64, round_off_paise: i64,
        total_paise: i64, allocated_advance_paise: i64, paid_paise: i64, balance_paise: i64, status: String, created_at: String,
    }
    let invoices: Vec<InvRow> = if pid_filter.is_empty() {
        sqlx::query_as(
            "SELECT i.id, i.invoice_number, i.patient_id, p.patient_number, p.full_name AS patient_name, i.doc_type, i.invoice_date,
                    i.subtotal_paise, i.discount_paise, i.taxable_paise, i.exempt_paise, i.cgst_paise, i.sgst_paise, i.igst_paise,
                    i.round_off_paise, i.total_paise, i.allocated_advance_paise, i.paid_paise, i.balance_paise, i.status, i.created_at
             FROM invoices i JOIN patients p ON p.id = i.patient_id
             WHERE i.branch_id = ? ORDER BY i.created_at DESC LIMIT 100",
        )
        .bind(&auth.active_branch_id)
        .fetch_all(&pool)
        .await?
    } else {
        sqlx::query_as(
            "SELECT i.id, i.invoice_number, i.patient_id, p.patient_number, p.full_name AS patient_name, i.doc_type, i.invoice_date,
                    i.subtotal_paise, i.discount_paise, i.taxable_paise, i.exempt_paise, i.cgst_paise, i.sgst_paise, i.igst_paise,
                    i.round_off_paise, i.total_paise, i.allocated_advance_paise, i.paid_paise, i.balance_paise, i.status, i.created_at
             FROM invoices i JOIN patients p ON p.id = i.patient_id
             WHERE i.patient_id = ? ORDER BY i.created_at DESC LIMIT 100",
        )
        .bind(&pid_filter)
        .fetch_all(&pool)
        .await?
    };

    let receipts: Vec<(String, String, String, String, String, String, String, Option<String>, String, String, i64, i64, i64, String)> = if pid_filter.is_empty() {
        sqlx::query_as(
            "SELECT r.id, r.receipt_number, r.patient_id, p.patient_number, p.full_name, r.receipt_date, r.receipt_type,
                    r.invoice_id, r.payment_mode, r.reference_no, r.amount_paise, r.unallocated_paise, r.refunded_paise, r.created_at
             FROM receipts r JOIN patients p ON p.id = r.patient_id
             WHERE r.branch_id = ? ORDER BY r.created_at DESC LIMIT 100",
        )
        .bind(&auth.active_branch_id)
        .fetch_all(&pool)
        .await?
    } else {
        sqlx::query_as(
            "SELECT r.id, r.receipt_number, r.patient_id, p.patient_number, p.full_name, r.receipt_date, r.receipt_type,
                    r.invoice_id, r.payment_mode, r.reference_no, r.amount_paise, r.unallocated_paise, r.refunded_paise, r.created_at
             FROM receipts r JOIN patients p ON p.id = r.patient_id
             WHERE r.patient_id = ? ORDER BY r.created_at DESC LIMIT 100",
        )
        .bind(&pid_filter)
        .fetch_all(&pool)
        .await?
    };

    // Unbilled accepted/completed treatment stages eligible for billing (minimal charge info — NO clinical notes!)
    let unbilled: Vec<(String, String, String, String, String, String, String, String, i64, Option<String>, String)> = if pid_filter.is_empty() {
        sqlx::query_as(
            "SELECT tpi.id, tp.plan_number, tp.patient_id, p.patient_number, p.full_name, tpi.stage_label,
                    tpi.procedure_name, tpi.tooth_fdi, tpi.line_total_paise, tpi.tax_profile_id, tpi.work_status
             FROM treatment_plan_items tpi
             JOIN treatment_plans tp ON tp.id = tpi.plan_id
             JOIN patients p ON p.id = tp.patient_id
             WHERE tp.branch_id = ? AND tpi.acceptance_status = 'accepted' AND tpi.billed_invoice_item_id IS NULL
               AND NOT EXISTS (SELECT 1 FROM invoice_items ii WHERE ii.plan_item_id = tpi.id)
             ORDER BY tp.created_at DESC LIMIT 100",
        )
        .bind(&auth.active_branch_id)
        .fetch_all(&pool)
        .await?
    } else {
        sqlx::query_as(
            "SELECT tpi.id, tp.plan_number, tp.patient_id, p.patient_number, p.full_name, tpi.stage_label,
                    tpi.procedure_name, tpi.tooth_fdi, tpi.line_total_paise, tpi.tax_profile_id, tpi.work_status
             FROM treatment_plan_items tpi
             JOIN treatment_plans tp ON tp.id = tpi.plan_id
             JOIN patients p ON p.id = tp.patient_id
             WHERE tp.patient_id = ? AND tpi.acceptance_status = 'accepted' AND tpi.billed_invoice_item_id IS NULL
               AND NOT EXISTS (SELECT 1 FROM invoice_items ii WHERE ii.plan_item_id = tpi.id)
             ORDER BY tp.created_at DESC LIMIT 100",
        )
        .bind(&pid_filter)
        .fetch_all(&pool)
        .await?
    };

    let today = today_ist_str();
    let closings: Vec<(String, String, i64, i64, i64, i64, i64, i64, String)> = sqlx::query_as(
        "SELECT dc.id, dc.closing_date, dc.cash_collected_paise, dc.upi_collected_paise, dc.card_collected_paise,
                dc.other_collected_paise, dc.refunds_paise, dc.net_collected_paise, u.full_name
         FROM daily_closings dc JOIN users u ON u.id = dc.closed_by
         WHERE dc.branch_id = ? ORDER BY dc.closing_date DESC LIMIT 15",
    )
    .bind(&auth.active_branch_id)
    .fetch_all(&pool)
    .await?;

    let inv_total: i64 = invoices.iter().map(|i| i.total_paise).sum();
    let bal_total: i64 = invoices.iter().map(|i| i.balance_paise).sum();
    let rcp_net_total: i64 = receipts.iter().map(|r| r.10 - r.12).sum();
    let unalloc_adv_total: i64 = receipts.iter().filter(|r| r.6 == "advance").map(|r| r.11).sum();

    Ok(Json(json!({
        "today": today,
        "summary": {
            "invoiced_total_paise": inv_total,
            "receipts_net_total_paise": rcp_net_total,
            "outstanding_balance_paise": bal_total,
            "unallocated_advance_paise": unalloc_adv_total,
        },
        "invoices": invoices.into_iter().map(|i| json!({
            "id": i.id, "invoice_number": i.invoice_number, "patient_id": i.patient_id, "patient_number": i.patient_number, "patient_name": i.patient_name,
            "doc_type": i.doc_type, "invoice_date": i.invoice_date, "subtotal_paise": i.subtotal_paise, "discount_paise": i.discount_paise,
            "taxable_paise": i.taxable_paise, "exempt_paise": i.exempt_paise, "cgst_paise": i.cgst_paise, "sgst_paise": i.sgst_paise,
            "igst_paise": i.igst_paise, "round_off_paise": i.round_off_paise, "total_paise": i.total_paise,
            "allocated_advance_paise": i.allocated_advance_paise, "paid_paise": i.paid_paise, "balance_paise": i.balance_paise,
            "status": i.status, "created_at": i.created_at
        })).collect::<Vec<_>>(),
        "receipts": receipts.into_iter().map(|r| json!({
            "id": r.0, "receipt_number": r.1, "patient_id": r.2, "patient_number": r.3, "patient_name": r.4,
            "receipt_date": r.5, "receipt_type": r.6, "invoice_id": r.7, "payment_mode": r.8,
            "reference_no": r.9, "amount_paise": r.10, "unallocated_paise": r.11, "refunded_paise": r.12, "created_at": r.13
        })).collect::<Vec<_>>(),
        "unbilled_stages": unbilled.into_iter().map(|u| json!({
            "plan_item_id": u.0, "plan_number": u.1, "patient_id": u.2, "patient_number": u.3,
            "patient_name": u.4, "stage_label": u.5, "procedure_name": u.6, "tooth_fdi": u.7,
            "amount_paise": u.8, "tax_profile_id": u.9, "work_status": u.10
        })).collect::<Vec<_>>(),
        "daily_closings": closings.into_iter().map(|c| json!({
            "id": c.0, "closing_date": c.1, "cash_paise": c.2, "upi_paise": c.3,
            "card_paise": c.4, "other_paise": c.5, "refunds_paise": c.6, "net_paise": c.7, "closed_by_name": c.8
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct InvoiceLineInput {
    pub plan_item_id: Option<String>,
    pub procedure_id: Option<String>,
    pub description: String,
    #[serde(default)]
    pub tooth_label: String,
    #[serde(default = "default_qty")]
    pub quantity_milli: i64,
    pub unit_rate_paise: i64,
    pub tax_profile_id: Option<String>,
}
fn default_qty() -> i64 { 1000 }

#[derive(Deserialize)]
pub struct CreateInvoiceReq {
    pub patient_id: String,
    #[serde(default)]
    pub discount_paise: i64,
    #[serde(default)]
    pub discount_reason: String,
    pub place_of_supply_state: Option<String>,
    pub place_of_supply_code: Option<String>,
    #[serde(default)]
    pub notes: String,
    pub lines: Vec<InvoiceLineInput>,
}

pub async fn create_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateInvoiceReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    if !auth.has_billing_write() {
        return Err(AppError::forbidden("PERMISSION_DENIED", "Only billing, reception, or clinic owner can issue invoices."));
    }
    if req.lines.is_empty() {
        return Err(AppError::validation("lines", "Add at least one billable line item."));
    }
    let idem_key = extract_idempotency_key(&headers);
    let payload_hash = sha256_hex(&format!(
        "{}|{}|{}|{}",
        req.patient_id,
        req.discount_paise,
        req.lines.len(),
        req.lines.iter().map(|l| format!("{}:{}:{}", l.description, l.unit_rate_paise, l.plan_item_id.as_deref().unwrap_or(""))).collect::<Vec<_>>().join(",")
    ));

    let mut conn = pool.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let result: ApiResult<(StatusCode, Json<Value>)> = (async {
        if let Some(ref k) = idem_key {
            let row: Option<(String, String, String, i64, String)> = sqlx::query_as(
                "SELECT user_id, endpoint, payload_hash, status_code, response_json FROM idempotency_keys WHERE idempotency_key = ?",
            )
            .bind(k).fetch_optional(&mut *conn).await?;
            if let Some((ou, oe, oh, sc, rj)) = row {
                if ou != auth.user_id || oe != "POST /api/v1/billing/invoices" || oh != payload_hash {
                    return Err(AppError::conflict("IDEMPOTENCY_CONFLICT", "Idempotency key reused with different invoice payload."));
                }
                let val: Value = serde_json::from_str(&rj).unwrap_or(json!({}));
                return Ok((StatusCode::from_u16(sc as u16).unwrap_or(StatusCode::OK), Json(val)));
            }
        }

        // Seller & buyer snapshots
        let branch: (String, String, String, String, String, String) = sqlx::query_as(
            "SELECT code, name, address_line1, state, state_code, gstin FROM branches WHERE id = ?",
        )
        .bind(&auth.active_branch_id).fetch_one(&mut *conn).await?;
        let patient: (String, String, String, String, String) = sqlx::query_as(
            "SELECT patient_number, full_name, phone, address_line1, state FROM patients WHERE id = ?",
        )
        .bind(&req.patient_id).fetch_optional(&mut *conn).await?.ok_or_else(|| AppError::not_found("Patient"))?;

        let pos_state = req.place_of_supply_state.clone().unwrap_or_else(|| branch.3.clone());
        let pos_code = req.place_of_supply_code.clone().unwrap_or_else(|| branch.4.clone());
        let is_interstate = pos_code != branch.4;

        let line_grosses: Vec<i64> = req.lines.iter().map(|l| line_gross_paise(l.unit_rate_paise, l.quantity_milli)).collect();
        let line_discounts = allocate_discount_paise(&line_grosses, req.discount_paise.max(0));

        let mut any_taxable = false;
        let mut computed_lines = Vec::new();
        for (idx, line) in req.lines.iter().enumerate() {
            // Duplicate billing guard
            if let Some(ref pi_id) = line.plan_item_id {
                let already: Option<String> = sqlx::query_scalar(
                    "SELECT ii.invoice_id FROM invoice_items ii WHERE ii.plan_item_id = ? LIMIT 1",
                )
                .bind(pi_id).fetch_optional(&mut *conn).await?;
                if let Some(existing_inv) = already {
                    return Err(AppError::conflict(
                        "DUPLICATE_BILLING",
                        "This treatment stage has already been billed on an existing invoice.",
                    )
                    .with_context(json!({ "existing_invoice_id": existing_inv })));
                }
            }

            // Require explicit tax profile (never silently treat missing tax config as zero!)
            let tp_row: (String, String, i64, i64, i64, i64) = if let Some(ref tpid) = line.tax_profile_id {
                sqlx::query_as("SELECT hsn_sac, tax_treatment, cgst_bps, sgst_bps, igst_bps, price_includes_tax FROM tax_profiles WHERE id = ?")
                    .bind(tpid).fetch_optional(&mut *conn).await?
                    .ok_or_else(|| AppError::new(StatusCode::BAD_REQUEST, "TAX_CONFIG_MISSING", "Selected tax profile was not found."))?
            } else {
                sqlx::query_as("SELECT hsn_sac, tax_treatment, cgst_bps, sgst_bps, igst_bps, price_includes_tax FROM tax_profiles WHERE code = 'HEALTH_EXEMPT' LIMIT 1")
                    .fetch_optional(&mut *conn).await?
                    .ok_or_else(|| AppError::new(StatusCode::BAD_REQUEST, "TAX_CONFIG_MISSING", "Default tax profile missing; configure tax profiles in Setup."))?
            };

            if tp_row.1 == "review_required" {
                return Err(AppError::new(
                    StatusCode::BAD_REQUEST,
                    "TAX_CONFIG_MISSING",
                    format!("Tax setup for '{}' requires professional review before issuing.", line.description),
                ));
            }
            if tp_row.1 == "taxable" && (tp_row.2 + tp_row.3 + tp_row.4 > 0) {
                any_taxable = true;
            }
            let calc = compute_tax_line(
                line_grosses[idx],
                line_discounts[idx],
                &tp_row.1,
                tp_row.2,
                tp_row.3,
                tp_row.4,
                tp_row.5 == 1,
                is_interstate,
            );
            computed_lines.push((line, tp_row.0, tp_row.1, calc));
        }

        let subtotal: i64 = line_grosses.iter().sum();
        let discount: i64 = line_discounts.iter().sum();
        let taxable: i64 = computed_lines.iter().map(|c| c.3.taxable_paise).sum();
        let exempt: i64 = computed_lines.iter().map(|c| c.3.exempt_paise).sum();
        let cgst: i64 = computed_lines.iter().map(|c| c.3.cgst_paise).sum();
        let sgst: i64 = computed_lines.iter().map(|c| c.3.sgst_paise).sum();
        let igst: i64 = computed_lines.iter().map(|c| c.3.igst_paise).sum();
        let pre_round: i64 = computed_lines.iter().map(|c| c.3.line_total_paise).sum();
        let (total_paise, round_off_paise) = round_to_rupee(pre_round);

        let doc_type = if any_taxable { "tax_invoice" } else { "bill_of_supply" };
        let series_type = if any_taxable { "invoice" } else { "bill_of_supply" };
        let today = today_ist_str();
        let fy = financial_year_from_iso(&today);
        let now = now_utc_rfc3339();

        // Next series number strictly inside this BEGIN IMMEDIATE lock
        let existing_series: Option<(String, String, i64, i64)> = sqlx::query_as(
            "SELECT id, prefix, next_number, padding FROM document_series WHERE branch_id = ? AND financial_year = ? AND doc_type = ?",
        )
        .bind(&auth.active_branch_id).bind(&fy).bind(series_type)
        .fetch_optional(&mut *conn).await?;
        let (sid, pref, num, pad) = match existing_series {
            Some(s) => s,
            None => {
                let nsid = Uuid::new_v4().to_string();
                let np = crate::db::series::default_prefix(series_type).to_string();
                sqlx::query("INSERT INTO document_series (id, branch_id, financial_year, doc_type, prefix, next_number, padding) VALUES (?, ?, ?, ?, ?, 1, 4)")
                    .bind(&nsid).bind(&auth.active_branch_id).bind(&fy).bind(series_type).bind(&np).execute(&mut *conn).await?;
                (nsid, np, 1, 4)
            }
        };
        sqlx::query("UPDATE document_series SET next_number = next_number + 1 WHERE id = ?").bind(&sid).execute(&mut *conn).await?;
        let inv_number = format!("{pref}/{}/{fy}/{num:0width$}", branch.0, width = pad as usize);

        let inv_id = Uuid::new_v4().to_string();
        let seller_snap = json!({ "branch": branch.1, "address": branch.2, "state": branch.3, "state_code": branch.4, "gstin": branch.5 });
        let buyer_snap = json!({ "patient_number": patient.0, "name": patient.1, "phone": patient.2, "address": patient.3, "state": patient.4 });

        sqlx::query(
            "INSERT INTO invoices (id, invoice_number, branch_id, patient_id, financial_year, doc_type, invoice_date, due_date, place_of_supply_state, place_of_supply_code, seller_snapshot_json, buyer_snapshot_json, subtotal_paise, discount_paise, discount_reason, taxable_paise, exempt_paise, cgst_paise, sgst_paise, igst_paise, round_off_paise, total_paise, allocated_advance_paise, paid_paise, credited_paise, balance_paise, status, notes, created_by, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, 0, 0, ?, 'issued', ?, ?, ?, ?)",
        )
        .bind(&inv_id).bind(&inv_number).bind(&auth.active_branch_id).bind(&req.patient_id).bind(&fy).bind(doc_type)
        .bind(&today).bind(&today).bind(&pos_state).bind(&pos_code)
        .bind(seller_snap.to_string()).bind(buyer_snap.to_string())
        .bind(subtotal).bind(discount).bind(&req.discount_reason)
        .bind(taxable).bind(exempt).bind(cgst).bind(sgst).bind(igst)
        .bind(round_off_paise).bind(total_paise).bind(total_paise)
        .bind(&req.notes).bind(&auth.user_id).bind(&now).bind(&now)
        .execute(&mut *conn).await?;

        for (line, hsn, treat, calc) in computed_lines {
            let item_id = Uuid::new_v4().to_string();
            sqlx::query(
                "INSERT INTO invoice_items (id, invoice_id, plan_item_id, procedure_id, provider_id, tooth_label, description, hsn_sac, tax_treatment, quantity_milli, unit_rate_paise, gross_paise, discount_paise, taxable_paise, exempt_paise, cgst_bps, sgst_bps, igst_bps, cgst_paise, sgst_paise, igst_paise, line_total_paise, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&item_id).bind(&inv_id).bind(&line.plan_item_id).bind(&line.procedure_id).bind(&auth.user_id)
            .bind(&line.tooth_label).bind(line.description.trim()).bind(&hsn).bind(&treat)
            .bind(line.quantity_milli).bind(line.unit_rate_paise).bind(calc.gross_paise)
            .bind(calc.discount_paise).bind(calc.taxable_paise).bind(calc.exempt_paise)
            .bind(calc.cgst_bps).bind(calc.sgst_bps).bind(calc.igst_bps)
            .bind(calc.cgst_paise).bind(calc.sgst_paise).bind(calc.igst_paise)
            .bind(calc.line_total_paise).bind(&now)
            .execute(&mut *conn).await?;

            if let Some(ref pi_id) = line.plan_item_id {
                sqlx::query("UPDATE treatment_plan_items SET billed_invoice_item_id = ?, updated_at = ? WHERE id = ?")
                    .bind(&item_id).bind(&now).bind(pi_id).execute(&mut *conn).await?;
            }
        }

        sqlx::query(
            "INSERT INTO audit_events (id, actor_id, actor_name, actor_role, branch_id, session_ref, entity_type, entity_id, linked_ids_json, action, reason, redacted_diff_json, correlation_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?, 'invoice', ?, ?, 'issue_invoice', 'Issued invoice/bill of supply', ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string()).bind(&auth.user_id).bind(&auth.full_name).bind(&auth.role).bind(&auth.active_branch_id)
        .bind(auth.session_ref()).bind(&inv_id).bind(serde_json::to_string(&vec![&req.patient_id]).unwrap_or_default())
        .bind(json!({ "invoice_number": inv_number, "total_paise": total_paise, "doc_type": doc_type }).to_string())
        .bind(&auth.correlation_id).bind(&now)
        .execute(&mut *conn).await?;

        let resp = json!({
            "id": inv_id, "invoice_number": inv_number, "doc_type": doc_type,
            "total_paise": total_paise, "balance_paise": total_paise, "status": "issued"
        });
        if let Some(ref k) = idem_key {
            sqlx::query(
                "INSERT INTO idempotency_keys (idempotency_key, user_id, endpoint, payload_hash, status_code, response_json, entity_id, created_at)
                 VALUES (?, ?, 'POST /api/v1/billing/invoices', ?, 201, ?, ?, ?)",
            )
            .bind(k).bind(&auth.user_id).bind(&payload_hash).bind(resp.to_string()).bind(&inv_id).bind(&now)
            .execute(&mut *conn).await?;
        }
        Ok((StatusCode::CREATED, Json(resp)))
    })
    .await;

    match result {
        Ok(ok) => {
            sqlx::query("COMMIT").execute(&mut *conn).await.ok();
            Ok(ok)
        }
        Err(e) => {
            sqlx::query("ROLLBACK").execute(&mut *conn).await.ok();
            Err(e)
        }
    }
}

#[derive(Deserialize)]
pub struct RecordReceiptReq {
    pub patient_id: String,
    pub receipt_type: String, // 'advance' | 'invoice_payment'
    pub invoice_id: Option<String>,
    pub payment_mode: String,
    #[serde(default)]
    pub reference_no: String,
    pub amount_paise: i64,
    #[serde(default)]
    pub notes: String,
}

pub async fn record_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RecordReceiptReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    if !auth.has_billing_write() {
        return Err(AppError::forbidden("PERMISSION_DENIED", "Only billing, reception, or clinic owner can record payments."));
    }
    if req.amount_paise <= 0 {
        return Err(AppError::validation("amount_paise", "Amount must be greater than zero."));
    }
    if req.receipt_type == "invoice_payment" && req.invoice_id.is_none() {
        return Err(AppError::validation("invoice_id", "Select an invoice for an invoice payment."));
    }
    let idem_key = extract_idempotency_key(&headers);
    let payload_hash = sha256_hex(&format!(
        "{}|{}|{}|{}|{}|{}",
        req.patient_id, req.receipt_type, req.invoice_id.as_deref().unwrap_or(""), req.payment_mode, req.amount_paise, req.reference_no
    ));

    let mut conn = pool.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;

    let result: ApiResult<(StatusCode, Json<Value>)> = (async {
        if let Some(ref k) = idem_key {
            let row: Option<(String, String, String, i64, String)> = sqlx::query_as(
                "SELECT user_id, endpoint, payload_hash, status_code, response_json FROM idempotency_keys WHERE idempotency_key = ?",
            )
            .bind(k).fetch_optional(&mut *conn).await?;
            if let Some((ou, oe, oh, sc, rj)) = row {
                if ou != auth.user_id || oe != "POST /api/v1/billing/receipts" || oh != payload_hash {
                    return Err(AppError::conflict("IDEMPOTENCY_CONFLICT", "Idempotency key reused with different payment payload."));
                }
                let val: Value = serde_json::from_str(&rj).unwrap_or(json!({}));
                return Ok((StatusCode::from_u16(sc as u16).unwrap_or(StatusCode::OK), Json(val)));
            }
        }

        let branch_code: String = sqlx::query_scalar("SELECT code FROM branches WHERE id = ?")
            .bind(&auth.active_branch_id).fetch_one(&mut *conn).await?;
        let today = today_ist_str();
        let fy = financial_year_from_iso(&today);
        let now = now_utc_rfc3339();

        let existing_series: Option<(String, String, i64, i64)> = sqlx::query_as(
            "SELECT id, prefix, next_number, padding FROM document_series WHERE branch_id = ? AND financial_year = ? AND doc_type = 'receipt'",
        )
        .bind(&auth.active_branch_id).bind(&fy).fetch_optional(&mut *conn).await?;
        let (sid, pref, num, pad) = match existing_series {
            Some(s) => s,
            None => {
                let nsid = Uuid::new_v4().to_string();
                sqlx::query("INSERT INTO document_series (id, branch_id, financial_year, doc_type, prefix, next_number, padding) VALUES (?, ?, ?, 'receipt', 'RCP', 1, 4)")
                    .bind(&nsid).bind(&auth.active_branch_id).bind(&fy).execute(&mut *conn).await?;
                (nsid, "RCP".into(), 1, 4)
            }
        };
        sqlx::query("UPDATE document_series SET next_number = next_number + 1 WHERE id = ?").bind(&sid).execute(&mut *conn).await?;
        let rcp_num = format!("{pref}/{branch_code}/{fy}/{num:0width$}", width = pad as usize);

        let rcp_id = Uuid::new_v4().to_string();
        let unalloc = if req.receipt_type == "advance" { req.amount_paise } else { 0 };

        if let Some(ref inv_id) = req.invoice_id {
            let bal: i64 = sqlx::query_scalar("SELECT balance_paise FROM invoices WHERE id = ?")
                .bind(inv_id).fetch_optional(&mut *conn).await?.ok_or_else(|| AppError::not_found("Invoice"))?;
            if req.amount_paise > bal {
                return Err(AppError::validation("amount_paise", format!("Payment exceeds invoice balance (₹{:.2}). Record extra as an advance.", bal as f64 / 100.0)));
            }
            let new_bal = bal - req.amount_paise;
            let new_status = if new_bal == 0 { "paid" } else { "part_paid" };
            sqlx::query("UPDATE invoices SET paid_paise = paid_paise + ?, balance_paise = ?, status = ?, version = version + 1, updated_at = ? WHERE id = ?")
                .bind(req.amount_paise).bind(new_bal).bind(new_status).bind(&now).bind(inv_id)
                .execute(&mut *conn).await?;
        }

        sqlx::query(
            "INSERT INTO receipts (id, receipt_number, branch_id, patient_id, financial_year, receipt_date, receipt_type, invoice_id, payment_mode, reference_no, amount_paise, unallocated_paise, refunded_paise, notes, received_by, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?)",
        )
        .bind(&rcp_id).bind(&rcp_num).bind(&auth.active_branch_id).bind(&req.patient_id)
        .bind(&fy).bind(&today).bind(&req.receipt_type).bind(&req.invoice_id)
        .bind(&req.payment_mode).bind(&req.reference_no).bind(req.amount_paise).bind(unalloc)
        .bind(&req.notes).bind(&auth.user_id).bind(&now)
        .execute(&mut *conn).await?;

        sqlx::query(
            "INSERT INTO audit_events (id, actor_id, actor_name, actor_role, branch_id, session_ref, entity_type, entity_id, linked_ids_json, action, reason, redacted_diff_json, correlation_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?, 'receipt', ?, ?, 'record_receipt', 'Posted payment receipt', ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string()).bind(&auth.user_id).bind(&auth.full_name).bind(&auth.role).bind(&auth.active_branch_id)
        .bind(auth.session_ref()).bind(&rcp_id).bind(serde_json::to_string(&vec![&req.patient_id]).unwrap_or_default())
        .bind(json!({ "receipt_number": rcp_num, "receipt_type": req.receipt_type, "payment_mode": req.payment_mode, "amount_paise": req.amount_paise }).to_string())
        .bind(&auth.correlation_id).bind(&now)
        .execute(&mut *conn).await?;

        let resp = json!({
            "id": rcp_id, "receipt_number": rcp_num, "receipt_type": req.receipt_type,
            "amount_paise": req.amount_paise, "unallocated_paise": unalloc
        });
        if let Some(ref k) = idem_key {
            sqlx::query(
                "INSERT INTO idempotency_keys (idempotency_key, user_id, endpoint, payload_hash, status_code, response_json, entity_id, created_at)
                 VALUES (?, ?, 'POST /api/v1/billing/receipts', ?, 201, ?, ?, ?)",
            )
            .bind(k).bind(&auth.user_id).bind(&payload_hash).bind(resp.to_string()).bind(&rcp_id).bind(&now)
            .execute(&mut *conn).await?;
        }
        Ok((StatusCode::CREATED, Json(resp)))
    })
    .await;

    match result {
        Ok(ok) => {
            sqlx::query("COMMIT").execute(&mut *conn).await.ok();
            Ok(ok)
        }
        Err(e) => {
            sqlx::query("ROLLBACK").execute(&mut *conn).await.ok();
            Err(e)
        }
    }
}

#[derive(Deserialize)]
pub struct AllocateAdvanceReq {
    pub receipt_id: String,
    pub invoice_id: String,
    pub amount_paise: i64,
}

/// Allocates an existing unallocated advance receipt to an invoice WITHOUT double-counting collections!
pub async fn allocate_advance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AllocateAdvanceReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    if !auth.has_billing_write() {
        return Err(AppError::forbidden("PERMISSION_DENIED", "Only billing, reception, or owner can allocate advances."));
    }
    if req.amount_paise <= 0 {
        return Err(AppError::validation("amount_paise", "Allocation amount must be positive."));
    }
    let mut tx = pool.begin().await?;
    let rcp: (String, String, i64) = sqlx::query_as("SELECT patient_id, branch_id, unallocated_paise FROM receipts WHERE id = ? AND receipt_type = 'advance'")
        .bind(&req.receipt_id).fetch_optional(&mut *tx).await?.ok_or_else(|| AppError::not_found("Advance receipt"))?;
    let inv: (String, i64) = sqlx::query_as("SELECT patient_id, balance_paise FROM invoices WHERE id = ?")
        .bind(&req.invoice_id).fetch_optional(&mut *tx).await?.ok_or_else(|| AppError::not_found("Invoice"))?;
    if rcp.0 != inv.0 {
        return Err(AppError::validation("invoice_id", "Advance and invoice must belong to the same patient."));
    }
    if req.amount_paise > rcp.2 {
        return Err(AppError::validation("amount_paise", "Amount exceeds remaining unallocated advance."));
    }
    if req.amount_paise > inv.1 {
        return Err(AppError::validation("amount_paise", "Amount exceeds invoice balance due."));
    }
    let now = now_utc_rfc3339();
    let new_unalloc = rcp.2 - req.amount_paise;
    let new_bal = inv.1 - req.amount_paise;
    let new_status = if new_bal == 0 { "paid" } else { "part_paid" };
    let alloc_id = Uuid::new_v4().to_string();

    sqlx::query("INSERT INTO advance_allocations (id, branch_id, patient_id, receipt_id, invoice_id, amount_paise, allocated_by, allocated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&alloc_id).bind(&rcp.1).bind(&rcp.0).bind(&req.receipt_id).bind(&req.invoice_id).bind(req.amount_paise).bind(&auth.user_id).bind(&now)
        .execute(&mut *tx).await?;
    sqlx::query("UPDATE receipts SET unallocated_paise = ? WHERE id = ?")
        .bind(new_unalloc).bind(&req.receipt_id).execute(&mut *tx).await?;
    sqlx::query("UPDATE invoices SET allocated_advance_paise = allocated_advance_paise + ?, balance_paise = ?, status = ?, version = version + 1, updated_at = ? WHERE id = ?")
        .bind(req.amount_paise).bind(new_bal).bind(new_status).bind(&now).bind(&req.invoice_id).execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: Some(&rcp.1),
        entity_type: "advance_allocation",
        entity_id: &alloc_id,
        linked_ids: vec![req.receipt_id, req.invoice_id, rcp.0],
        action: "allocate_advance",
        reason: "Allocated advance to invoice (no duplicate collection)",
        redacted_diff: json!({ "amount_paise": req.amount_paise, "remaining_unallocated_paise": new_unalloc, "invoice_balance_paise": new_bal }),
    }).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "allocation_id": alloc_id, "remaining_unallocated_paise": new_unalloc, "invoice_balance_paise": new_bal })))
}

#[derive(Deserialize)]
pub struct CreditNoteReq {
    pub invoice_id: String,
    pub amount_paise: i64,
    pub reason: String,
}

pub async fn create_credit_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreditNoteReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "billing"], "POST /api/v1/billing/credit-notes").await?;
    if req.amount_paise <= 0 || req.reason.trim().len() < 3 {
        return Err(AppError::validation("reason", "Provide a positive amount and reason."));
    }
    let mut tx = pool.begin().await?;
    let inv: (String, String, i64, i64) = sqlx::query_as("SELECT branch_id, patient_id, total_paise, balance_paise FROM invoices WHERE id = ?")
        .bind(&req.invoice_id).fetch_optional(&mut *tx).await?.ok_or_else(|| AppError::not_found("Invoice"))?;
    if req.amount_paise > inv.2 {
        return Err(AppError::validation("amount_paise", "Credit note cannot exceed invoice total."));
    }
    let branch_code: String = sqlx::query_scalar("SELECT code FROM branches WHERE id = ?").bind(&inv.0).fetch_one(&mut *tx).await?;
    let today = today_ist_str();
    let fy = financial_year_from_iso(&today);
    let cn_num = next_document_number(&mut tx, &inv.0, &branch_code, &fy, "credit_note").await?;
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query("INSERT INTO credit_notes (id, credit_note_number, branch_id, patient_id, invoice_id, financial_year, note_date, reason, amount_paise, approved_by, created_by, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&id).bind(&cn_num).bind(&inv.0).bind(&inv.1).bind(&req.invoice_id).bind(&fy).bind(&today)
        .bind(req.reason.trim()).bind(req.amount_paise).bind(&auth.user_id).bind(&auth.user_id).bind(&now)
        .execute(&mut *tx).await?;
    let new_bal = (inv.3 - req.amount_paise).max(0);
    sqlx::query("UPDATE invoices SET credited_paise = credited_paise + ?, balance_paise = ?, status = CASE WHEN ? = 0 THEN 'credited' ELSE status END, version = version + 1, updated_at = ? WHERE id = ?")
        .bind(req.amount_paise).bind(new_bal).bind(new_bal).bind(&now).bind(&req.invoice_id).execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: Some(&inv.0),
        entity_type: "credit_note",
        entity_id: &id,
        linked_ids: vec![req.invoice_id, inv.1],
        action: "issue_credit_note",
        reason: req.reason.trim(),
        redacted_diff: json!({ "credit_note_number": cn_num, "amount_paise": req.amount_paise }),
    }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "credit_note_number": cn_num, "invoice_balance_paise": new_bal }))))
}

#[derive(Deserialize)]
pub struct DailyCloseReq {
    pub closing_date: Option<String>,
    #[serde(default)]
    pub notes: String,
}

pub async fn close_day(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DailyCloseReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["clinic_owner", "billing"], "POST /api/v1/billing/daily-closing").await?;
    let date = req.closing_date.unwrap_or_else(today_ist_str);
    let cash: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(amount_paise),0) FROM receipts WHERE branch_id=? AND receipt_date=? AND payment_mode='CASH'")
        .bind(&auth.active_branch_id).bind(&date).fetch_one(&pool).await.unwrap_or(0);
    let upi: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(amount_paise),0) FROM receipts WHERE branch_id=? AND receipt_date=? AND payment_mode='UPI'")
        .bind(&auth.active_branch_id).bind(&date).fetch_one(&pool).await.unwrap_or(0);
    let card: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(amount_paise),0) FROM receipts WHERE branch_id=? AND receipt_date=? AND payment_mode='CARD'")
        .bind(&auth.active_branch_id).bind(&date).fetch_one(&pool).await.unwrap_or(0);
    let other: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(amount_paise),0) FROM receipts WHERE branch_id=? AND receipt_date=? AND payment_mode NOT IN ('CASH','UPI','CARD')")
        .bind(&auth.active_branch_id).bind(&date).fetch_one(&pool).await.unwrap_or(0);
    let refunds: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(amount_paise),0) FROM refunds WHERE branch_id=? AND refund_date=?")
        .bind(&auth.active_branch_id).bind(&date).fetch_one(&pool).await.unwrap_or(0);
    let net = cash + upi + card + other - refunds;
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query(
        "INSERT INTO daily_closings (id, branch_id, closing_date, cash_collected_paise, upi_collected_paise, card_collected_paise, other_collected_paise, refunds_paise, net_collected_paise, notes, closed_by, closed_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(branch_id, closing_date) DO UPDATE SET cash_collected_paise=excluded.cash_collected_paise, upi_collected_paise=excluded.upi_collected_paise,
         card_collected_paise=excluded.card_collected_paise, other_collected_paise=excluded.other_collected_paise, refunds_paise=excluded.refunds_paise,
         net_collected_paise=excluded.net_collected_paise, notes=excluded.notes, closed_by=excluded.closed_by, closed_at=excluded.closed_at",
    )
    .bind(&id).bind(&auth.active_branch_id).bind(&date).bind(cash).bind(upi).bind(card).bind(other).bind(refunds).bind(net).bind(&req.notes).bind(&auth.user_id).bind(&now)
    .execute(&pool).await?;
    Ok(Json(json!({ "ok": true, "closing_date": date, "cash_paise": cash, "upi_paise": upi, "card_paise": card, "other_paise": other, "refunds_paise": refunds, "net_paise": net })))
}

pub async fn get_invoice_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    if !auth.has_billing_read() {
        return Err(AppError::forbidden("PERMISSION_DENIED", "Billing view denied."));
    }
    #[derive(sqlx::FromRow)]
    struct InvDetailRow {
        id: String, invoice_number: String, branch_id: String, patient_id: String, financial_year: String,
        doc_type: String, invoice_date: String, due_date: Option<String>,
        place_of_supply_state: String, place_of_supply_code: String, seller_snapshot_json: String, buyer_snapshot_json: String,
        subtotal_paise: i64, discount_paise: i64, taxable_paise: i64, exempt_paise: i64,
        cgst_paise: i64, sgst_paise: i64, igst_paise: i64, round_off_paise: i64, total_paise: i64,
        allocated_advance_paise: i64, paid_paise: i64, credited_paise: i64, balance_paise: i64,
        status: String, notes: String, created_by_name: String,
    }
    let inv: InvDetailRow = sqlx::query_as(
        "SELECT i.id, i.invoice_number, i.branch_id, i.patient_id, i.financial_year, i.doc_type, i.invoice_date, i.due_date,
                i.place_of_supply_state, i.place_of_supply_code, i.seller_snapshot_json, i.buyer_snapshot_json,
                i.subtotal_paise, i.discount_paise, i.taxable_paise, i.exempt_paise, i.cgst_paise, i.sgst_paise,
                i.igst_paise, i.round_off_paise, i.total_paise, i.allocated_advance_paise, i.paid_paise,
                i.credited_paise, i.balance_paise, i.status, i.notes, u.full_name AS created_by_name
         FROM invoices i
         LEFT JOIN users u ON u.id = i.created_by
         WHERE i.id = ?",
    )
    .bind(&id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Invoice"))?;
    auth.require_branch(&pool, &inv.branch_id, "GET /api/v1/billing/invoices/:id").await?;

    let branch_info: (String, String, String, String, String, String, String, String, String, String, String) = sqlx::query_as(
        "SELECT code, name, address_line1, address_line2, city, state, state_code, pin_code, phone, email, gstin
         FROM branches WHERE id = ?",
    )
    .bind(&inv.branch_id)
    .fetch_one(&pool)
    .await?;

    // Non-clinical patient identity & contact fields for billing stationery ONLY.
    let patient_info: (String, String, String, String, String, String, String, String, String, String) = sqlx::query_as(
        "SELECT patient_number, full_name, phone, email, address_line1, city, state, pin_code, guardian_name, guardian_relation
         FROM patients WHERE id = ?",
    )
    .bind(&inv.patient_id)
    .fetch_one(&pool)
    .await?;

    #[derive(sqlx::FromRow)]
    struct InvItemDetailRow {
        id: String, description: String, tooth_label: String, hsn_sac: String, tax_treatment: String,
        quantity_milli: i64, unit_rate_paise: i64, gross_paise: i64, discount_paise: i64,
        taxable_paise: i64, exempt_paise: i64, cgst_bps: i64, sgst_bps: i64, igst_bps: i64,
        cgst_paise: i64, sgst_paise: i64, igst_paise: i64, line_total_paise: i64, provider_name: String,
    }
    let items: Vec<InvItemDetailRow> = sqlx::query_as(
        "SELECT ii.id, ii.description, ii.tooth_label, ii.hsn_sac, ii.tax_treatment, ii.quantity_milli,
                ii.unit_rate_paise, ii.gross_paise, ii.discount_paise, ii.taxable_paise, ii.exempt_paise,
                ii.cgst_bps, ii.sgst_bps, ii.igst_bps, ii.cgst_paise, ii.sgst_paise, ii.igst_paise,
                ii.line_total_paise, COALESCE(u.full_name, '') AS provider_name
         FROM invoice_items ii
         LEFT JOIN users u ON u.id = ii.provider_id
         WHERE ii.invoice_id = ?
         ORDER BY ii.created_at ASC, ii.id ASC",
    )
    .bind(&id).fetch_all(&pool).await?;

    // Ordered payment & advance allocation history linked to this invoice.
    let direct_payments: Vec<(String, String, String, String, i64, String)> = sqlx::query_as(
        "SELECT receipt_number, receipt_date, payment_mode, reference_no, amount_paise, created_at
         FROM receipts WHERE invoice_id = ? AND receipt_type = 'invoice_payment'
         ORDER BY receipt_date ASC, created_at ASC",
    )
    .bind(&id).fetch_all(&pool).await?;

    let alloc_payments: Vec<(String, String, String, String, i64, String)> = sqlx::query_as(
        "SELECT r.receipt_number, substr(a.allocated_at, 1, 10), r.payment_mode, r.reference_no, a.amount_paise, a.allocated_at
         FROM advance_allocations a
         JOIN receipts r ON r.id = a.receipt_id
         WHERE a.invoice_id = ?
         ORDER BY a.allocated_at ASC",
    )
    .bind(&id).fetch_all(&pool).await?;

    let mut payments: Vec<Value> = Vec::new();
    for p in alloc_payments {
        payments.push(json!({
            "receipt_number": p.0, "date": p.1, "kind": "advance_applied",
            "payment_mode": p.2, "reference_no": p.3, "amount_paise": p.4, "sort_key": p.5
        }));
    }
    for p in direct_payments {
        payments.push(json!({
            "receipt_number": p.0, "date": p.1, "kind": "invoice_payment",
            "payment_mode": p.2, "reference_no": p.3, "amount_paise": p.4, "sort_key": p.5
        }));
    }
    payments.sort_by(|a, b| {
        let sa = a.get("sort_key").and_then(|v| v.as_str()).unwrap_or("");
        let sb = b.get("sort_key").and_then(|v| v.as_str()).unwrap_or("");
        sa.cmp(sb)
    });

    let credit_notes: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT credit_note_number, note_date, reason, amount_paise
         FROM credit_notes WHERE invoice_id = ? ORDER BY note_date ASC, created_at ASC",
    )
    .bind(&id).fetch_all(&pool).await?;

    // Notice: sensitive clinical notes are NEVER included in printable financial invoices/receipts!
    Ok(Json(json!({
        "invoice": {
            "id": inv.id, "invoice_number": inv.invoice_number, "financial_year": inv.financial_year,
            "doc_type": inv.doc_type, "invoice_date": inv.invoice_date, "due_date": inv.due_date,
            "place_of_supply_state": inv.place_of_supply_state, "place_of_supply_code": inv.place_of_supply_code,
            "seller": serde_json::from_str::<Value>(&inv.seller_snapshot_json).unwrap_or(json!({})),
            "buyer": serde_json::from_str::<Value>(&inv.buyer_snapshot_json).unwrap_or(json!({})),
            "subtotal_paise": inv.subtotal_paise, "discount_paise": inv.discount_paise, "taxable_paise": inv.taxable_paise,
            "exempt_paise": inv.exempt_paise, "cgst_paise": inv.cgst_paise, "sgst_paise": inv.sgst_paise, "igst_paise": inv.igst_paise,
            "round_off_paise": inv.round_off_paise, "total_paise": inv.total_paise, "allocated_advance_paise": inv.allocated_advance_paise,
            "paid_paise": inv.paid_paise, "credited_paise": inv.credited_paise, "balance_paise": inv.balance_paise,
            "status": inv.status, "notes": inv.notes, "created_by_name": inv.created_by_name,
        },
        "branch": {
            "code": branch_info.0, "name": branch_info.1, "address_line1": branch_info.2, "address_line2": branch_info.3,
            "city": branch_info.4, "state": branch_info.5, "state_code": branch_info.6, "pin_code": branch_info.7,
            "phone": branch_info.8, "email": branch_info.9, "gstin": branch_info.10,
        },
        "patient": {
            "patient_number": patient_info.0, "full_name": patient_info.1, "phone": patient_info.2, "email": patient_info.3,
            "address_line1": patient_info.4, "city": patient_info.5, "state": patient_info.6, "pin_code": patient_info.7,
            "guardian_name": patient_info.8, "guardian_relation": patient_info.9,
        },
        "items": items.into_iter().map(|it| json!({
            "id": it.id, "description": it.description, "tooth_label": it.tooth_label, "hsn_sac": it.hsn_sac,
            "tax_treatment": it.tax_treatment, "quantity_milli": it.quantity_milli, "unit_rate_paise": it.unit_rate_paise,
            "gross_paise": it.gross_paise, "discount_paise": it.discount_paise, "taxable_paise": it.taxable_paise,
            "exempt_paise": it.exempt_paise, "cgst_bps": it.cgst_bps, "sgst_bps": it.sgst_bps, "igst_bps": it.igst_bps,
            "cgst_paise": it.cgst_paise, "sgst_paise": it.sgst_paise, "igst_paise": it.igst_paise,
            "line_total_paise": it.line_total_paise, "provider_name": it.provider_name
        })).collect::<Vec<_>>(),
        "payments": payments,
        "credit_notes": credit_notes.into_iter().map(|c| json!({
            "credit_note_number": c.0, "note_date": c.1, "reason": c.2, "amount_paise": c.3
        })).collect::<Vec<_>>(),
    })))
}
