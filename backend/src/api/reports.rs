use crate::audit::build_trace;
use crate::auth::authenticate_request;
use crate::domain::csv::build_csv;
use crate::domain::dates::today_ist_str;
use crate::domain::money::format_inr;
use crate::errors::{ApiResult, AppError};
use crate::licensing::require_module_enabled;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct ReportQuery {
    pub report: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub scope: Option<String>, // "branch" | "all" (requires multi_clinic)
    pub format: Option<String>, // "json" | "csv"
}

pub async fn run_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ReportQuery>,
) -> ApiResult<Response> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    let report = q.report.unwrap_or_else(|| "daily_schedule".to_string());
    let from = q.from.unwrap_or_else(|| "2020-01-01".to_string());
    let to = q.to.unwrap_or_else(today_ist_str);
    let all_branches = q.scope.as_deref() == Some("all");
    if all_branches {
        require_module_enabled(&pool, state.config.mode, &auth, "multi_clinic", "GET /api/v1/reports?scope=all").await?;
        if !auth.all_branches_access {
            return Err(AppError::forbidden("BRANCH_SCOPE_DENIED", "You do not have cross-branch report access."));
        }
    }
    if report == "analytics_overview" {
        require_module_enabled(&pool, state.config.mode, &auth, "practice_analytics", "GET /api/v1/reports?report=analytics_overview").await?;
    }

    let branch_clause = if all_branches { "1=1" } else { "branch_id = ?" };
    let columns: Vec<&str>;
    let mut rows: Vec<Vec<Value>> = Vec::new();
    let mut trace_links: Vec<Value> = Vec::new();
    let formula_note: String;
    let mut totals = json!({});

    match report.as_str() {
        "receivable_ageing" => {
            formula_note = "Balance Due = Total Invoiced − Credits − Allocated Advances − Direct Payments. Only issued/part_paid invoices shown. Unallocated patient advances are listed separately in Deposits.".into();
            columns = vec!["Invoice", "Date", "Patient", "Total (INR)", "Paid/Alloc (INR)", "Balance Due (INR)", "Status"];
            let sql = format!(
                "SELECT i.id, i.invoice_number, i.invoice_date, p.full_name, i.total_paise, (i.paid_paise + i.allocated_advance_paise), i.balance_paise, i.status
                 FROM invoices i JOIN patients p ON p.id = i.patient_id
                 WHERE i.balance_paise > 0 AND i.invoice_date BETWEEN ? AND ? AND {}
                 ORDER BY i.invoice_date ASC, i.invoice_number ASC",
                branch_clause.replace("branch_id", "i.branch_id")
            );
            let mut qry = sqlx::query_as::<_, (String, String, String, String, i64, i64, i64, String)>(&sql).bind(&from).bind(&to);
            if !all_branches { qry = qry.bind(&auth.active_branch_id); }
            let data = qry.fetch_all(&pool).await?;
            let mut sum_due = 0i64;
            for r in data {
                sum_due += r.6;
                rows.push(vec![json!(r.1), json!(r.2), json!(r.3), json!(format_inr(r.4)), json!(format_inr(r.5)), json!(format_inr(r.6)), json!(r.7)]);
                trace_links.push(json!({ "entity_type": "invoice", "entity_id": r.0 }));
            }
            totals = json!({ "total_due_paise": sum_due, "total_due_formatted": format_inr(sum_due) });
        }
        "collections" => {
            formula_note = "Collections = Sum of committed Receipts (net of Refunds). Each advance is counted ONCE on receipt date; allocating an advance later NEVER double-counts collections.".into();
            columns = vec!["Receipt", "Date", "Patient", "Type", "Mode", "Amount (INR)", "Unallocated (INR)", "Refunded (INR)"];
            let sql = format!(
                "SELECT r.id, r.receipt_number, r.receipt_date, p.full_name, r.receipt_type, r.payment_mode, r.amount_paise, r.unallocated_paise, r.refunded_paise
                 FROM receipts r JOIN patients p ON p.id = r.patient_id
                 WHERE r.receipt_date BETWEEN ? AND ? AND {}
                 ORDER BY r.receipt_date ASC, r.receipt_number ASC",
                branch_clause.replace("branch_id", "r.branch_id")
            );
            let mut qry = sqlx::query_as::<_, (String, String, String, String, String, String, i64, i64, i64)>(&sql).bind(&from).bind(&to);
            if !all_branches { qry = qry.bind(&auth.active_branch_id); }
            let data = qry.fetch_all(&pool).await?;
            let sum_gross: i64 = data.iter().map(|r| r.6).sum();
            let sum_ref: i64 = data.iter().map(|r| r.8).sum();
            let sum_unalloc: i64 = data.iter().map(|r| r.7).sum();
            for r in data {
                rows.push(vec![json!(r.1), json!(r.2), json!(r.3), json!(r.4), json!(r.5), json!(format_inr(r.6)), json!(format_inr(r.7)), json!(format_inr(r.8))]);
                trace_links.push(json!({ "entity_type": "receipt", "entity_id": r.0 }));
            }
            totals = json!({
                "gross_collected_paise": sum_gross, "refunded_paise": sum_ref,
                "net_collected_paise": sum_gross - sum_ref, "unallocated_advance_paise": sum_unalloc
            });
        }
        "unbilled_work" => {
            formula_note = "Accepted treatment plan stages not yet linked to any invoice item. Accepted estimates are NOT earned revenue.".into();
            columns = vec!["Plan", "Patient", "Stage", "Procedure", "Work Status", "Estimate (INR)"];
            let sql = format!(
                "SELECT tp.id, tp.plan_number, p.full_name, tpi.stage_label, tpi.procedure_name, tpi.work_status, tpi.line_total_paise
                 FROM treatment_plan_items tpi
                 JOIN treatment_plans tp ON tp.id = tpi.plan_id
                 JOIN patients p ON p.id = tp.patient_id
                 WHERE tpi.acceptance_status = 'accepted' AND tpi.billed_invoice_item_id IS NULL
                   AND NOT EXISTS (SELECT 1 FROM invoice_items ii WHERE ii.plan_item_id = tpi.id)
                   AND {}
                 ORDER BY tp.created_at DESC",
                branch_clause.replace("branch_id", "tp.branch_id")
            );
            let mut qry = sqlx::query_as::<_, (String, String, String, String, String, String, i64)>(&sql);
            if !all_branches { qry = qry.bind(&auth.active_branch_id); }
            let data = qry.fetch_all(&pool).await?;
            let sum_est: i64 = data.iter().map(|r| r.6).sum();
            for r in data {
                rows.push(vec![json!(r.1), json!(r.2), json!(r.3), json!(r.4), json!(r.5), json!(format_inr(r.6))]);
                trace_links.push(json!({ "entity_type": "treatment_plan", "entity_id": r.0 }));
            }
            totals = json!({ "unbilled_planned_paise": sum_est });
        }
        "cancellations" => {
            formula_note = "Cancelled and no-show appointments for operational review (no clinical details).".into();
            columns = vec!["Date", "Time", "Patient", "Dentist", "Chair", "Status", "Reason"];
            let sql = format!(
                "SELECT a.id, a.appt_date, a.start_time, p.full_name, u.full_name, c.name, a.status, a.cancellation_reason
                 FROM appointments a JOIN patients p ON p.id = a.patient_id JOIN users u ON u.id = a.dentist_id JOIN chairs c ON c.id = a.chair_id
                 WHERE a.status IN ('cancelled','no_show') AND a.appt_date BETWEEN ? AND ? AND {}
                 ORDER BY a.appt_date ASC, a.start_time ASC",
                branch_clause.replace("branch_id", "a.branch_id")
            );
            let mut qry = sqlx::query_as::<_, (String, String, String, String, String, String, String, String)>(&sql).bind(&from).bind(&to);
            if !all_branches { qry = qry.bind(&auth.active_branch_id); }
            let data = qry.fetch_all(&pool).await?;
            totals = json!({ "count": data.len() });
            for r in data {
                rows.push(vec![json!(r.1), json!(r.2), json!(r.3), json!(r.4), json!(r.5), json!(r.6), json!(r.7)]);
                trace_links.push(json!({ "entity_type": "appointment", "entity_id": r.0 }));
            }
        }
        "lab_pending" => {
            // Allowed read-only historical report even when lab module disabled!
            formula_note = "Read-only laboratory history & pending obligations (preserved even if Laboratory add-on is disabled).".into();
            columns = vec!["Case #", "Patient", "Tooth", "Prosthesis", "Due Date", "Lab Bill", "Patient Fee", "Status"];
            let sql = format!(
                "SELECT l.id, l.case_number, p.full_name, l.tooth_fdi, l.prosthesis_type, l.due_date, l.lab_bill_paise, l.patient_fee_paise, l.status
                 FROM lab_cases l JOIN patients p ON p.id = l.patient_id
                 WHERE {} ORDER BY l.due_date ASC, l.case_number ASC",
                branch_clause.replace("branch_id", "l.branch_id")
            );
            let mut qry = sqlx::query_as::<_, (String, String, String, String, String, String, i64, i64, String)>(&sql);
            if !all_branches { qry = qry.bind(&auth.active_branch_id); }
            let data = qry.fetch_all(&pool).await?;
            let sum_lab: i64 = data.iter().map(|r| r.6).sum();
            let sum_fee: i64 = data.iter().map(|r| r.7).sum();
            let cnt = data.len();
            for r in data {
                rows.push(vec![json!(r.1), json!(r.2), json!(r.3), json!(r.4), json!(r.5), json!(format_inr(r.6)), json!(format_inr(r.7)), json!(r.8)]);
                trace_links.push(json!({ "entity_type": "lab_case", "entity_id": r.0 }));
            }
            totals = json!({
                "cases_count": cnt,
                "lab_bill_total_paise": sum_lab,
                "patient_fee_total_paise": sum_fee
            });
        }
        "analytics_overview" => {
            formula_note = "Chair Utilization = Booked active minutes / (Active chairs × 600 open mins/day). Plan Acceptance = Accepted estimate ₹ / Total presented ₹. Provider Collections = Invoiced line credits from committed receipts.".into();
            columns = vec!["Metric", "Value", "Definition / Source"];
            let booked_mins: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(duration_minutes),0) FROM appointments WHERE status NOT IN ('cancelled','no_show') AND appt_date BETWEEN ? AND ?")
                .bind(&from).bind(&to).fetch_one(&pool).await.unwrap_or(0);
            let chairs_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM chairs WHERE active = 1").fetch_one(&pool).await.unwrap_or(1);
            let total_plan: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(line_total_paise),0) FROM treatment_plan_items").fetch_one(&pool).await.unwrap_or(0);
            let acc_plan: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(line_total_paise),0) FROM treatment_plan_items WHERE acceptance_status='accepted'").fetch_one(&pool).await.unwrap_or(0);
            let enq_total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM enquiries").fetch_one(&pool).await.unwrap_or(0);
            let enq_conv: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM enquiries WHERE status='converted'").fetch_one(&pool).await.unwrap_or(0);
            let util_bps = if chairs_cnt > 0 { ((booked_mins as i128) * 10000) / ((chairs_cnt * 600 * 30) as i128) } else { 0 };
            let acc_bps = if total_plan > 0 { ((acc_plan as i128) * 10000) / (total_plan as i128) } else { 0 };
            rows.push(vec![json!("Booked chair minutes"), json!(format!("{booked_mins} mins")), json!("Active non-cancelled appointments")]);
            rows.push(vec![json!("30-day chair utilization"), json!(format!("{}.{}%", util_bps / 100, (util_bps % 100).abs())), json!(format!("{chairs_cnt} active chairs × 600 mins/day"))]);
            rows.push(vec![json!("Plan acceptance (by ₹)"), json!(format!("{}.{}%", acc_bps / 100, (acc_bps % 100).abs())), json!(format!("{} accepted of {}", format_inr(acc_plan), format_inr(total_plan)))]);
            rows.push(vec![json!("Enquiry conversion"), json!(format!("{enq_conv} / {enq_total}")), json!("Enquiries converted to registered patients")]);
            totals = json!({ "booked_minutes": booked_mins, "accepted_plan_paise": acc_plan, "presented_plan_paise": total_plan });
        }
        _ => {
            // Default: daily_schedule operational report
            formula_note = "Operational appointment schedule summary (no clinical notes exposed).".into();
            columns = vec!["Date", "Time", "Patient", "Dentist", "Chair", "Duration (m)", "Status"];
            let sql = format!(
                "SELECT a.id, a.appt_date, a.start_time, p.full_name, u.full_name, c.name, a.duration_minutes, a.status
                 FROM appointments a JOIN patients p ON p.id = a.patient_id JOIN users u ON u.id = a.dentist_id JOIN chairs c ON c.id = a.chair_id
                 WHERE a.appt_date BETWEEN ? AND ? AND {}
                 ORDER BY a.appt_date ASC, a.start_time ASC LIMIT 200",
                branch_clause.replace("branch_id", "a.branch_id")
            );
            let mut qry = sqlx::query_as::<_, (String, String, String, String, String, String, i64, String)>(&sql).bind(&from).bind(&to);
            if !all_branches { qry = qry.bind(&auth.active_branch_id); }
            let data = qry.fetch_all(&pool).await?;
            totals = json!({ "appointments_count": data.len() });
            for r in data {
                rows.push(vec![json!(r.1), json!(r.2), json!(r.3), json!(r.4), json!(r.5), json!(r.6), json!(r.7)]);
                trace_links.push(json!({ "entity_type": "appointment", "entity_id": r.0 }));
            }
        }
    }

    if q.format.as_deref() == Some("csv") {
        let str_rows: Vec<Vec<String>> = rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|v| match v {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .collect()
            })
            .collect();
        let csv_data = build_csv(&columns, &str_rows).map_err(|e| AppError::internal(&e))?;
        return Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, "text/csv; charset=utf-8")
            .header(CONTENT_DISPOSITION, format!("attachment; filename=\"chairbook_{report}.csv\""))
            .body(axum::body::Body::from(csv_data))
            .map_err(|e| AppError::internal(&e.to_string()));
    }

    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(
            json!({
                "report": report,
                "from": from,
                "to": to,
                "scope": if all_branches { "all" } else { "branch" },
                "formula_note": formula_note,
                "columns": columns,
                "rows": rows,
                "trace_links": trace_links,
                "totals": totals,
            })
            .to_string(),
        ))
        .map_err(|e| AppError::internal(&e.to_string()))?)
}

pub async fn trace_entity(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((entity_type, entity_id)): Path<(String, String)>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    let trace = build_trace(&pool, &auth, &entity_type, &entity_id).await?;
    Ok(Json(trace))
}
