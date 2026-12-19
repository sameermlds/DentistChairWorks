use crate::auth::AuthContext;
use crate::domain::dates::now_utc_rfc3339;
use crate::errors::ApiResult;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{Sqlite, SqlitePool, Transaction};
use uuid::Uuid;

pub struct AuditEntry<'a> {
    pub auth: &'a AuthContext,
    pub branch_id: Option<&'a str>,
    pub entity_type: &'a str,
    pub entity_id: &'a str,
    pub linked_ids: Vec<String>,
    pub action: &'a str,
    pub reason: &'a str,
    /// NEVER put raw clinical note content, passwords, secrets, or sensitive payloads here!
    pub redacted_diff: Value,
}

pub async fn log_audit_tx(tx: &mut Transaction<'_, Sqlite>, entry: AuditEntry<'_>) -> ApiResult<String> {
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query(
        "INSERT INTO audit_events
         (id, actor_id, actor_name, actor_role, branch_id, session_ref, entity_type, entity_id,
          linked_ids_json, action, reason, redacted_diff_json, correlation_id, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&entry.auth.user_id)
    .bind(&entry.auth.full_name)
    .bind(&entry.auth.role)
    .bind(entry.branch_id.unwrap_or(&entry.auth.active_branch_id))
    .bind(entry.auth.session_ref())
    .bind(entry.entity_type)
    .bind(entry.entity_id)
    .bind(serde_json::to_string(&entry.linked_ids).unwrap_or_else(|_| "[]".to_string()))
    .bind(entry.action)
    .bind(entry.reason)
    .bind(serde_json::to_string(&entry.redacted_diff).unwrap_or_else(|_| "{}".to_string()))
    .bind(&entry.auth.correlation_id)
    .bind(&now)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

pub async fn log_audit_pool(pool: &SqlitePool, entry: AuditEntry<'_>) -> ApiResult<String> {
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query(
        "INSERT INTO audit_events
         (id, actor_id, actor_name, actor_role, branch_id, session_ref, entity_type, entity_id,
          linked_ids_json, action, reason, redacted_diff_json, correlation_id, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&entry.auth.user_id)
    .bind(&entry.auth.full_name)
    .bind(&entry.auth.role)
    .bind(entry.branch_id.unwrap_or(&entry.auth.active_branch_id))
    .bind(entry.auth.session_ref())
    .bind(entry.entity_type)
    .bind(entry.entity_id)
    .bind(serde_json::to_string(&entry.linked_ids).unwrap_or_else(|_| "[]".to_string()))
    .bind(entry.action)
    .bind(entry.reason)
    .bind(serde_json::to_string(&entry.redacted_diff).unwrap_or_else(|_| "{}".to_string()))
    .bind(&entry.auth.correlation_id)
    .bind(&now)
    .execute(pool)
    .await?;
    Ok(id)
}

pub async fn log_system_audit(
    pool: &SqlitePool,
    entity_type: &str,
    entity_id: &str,
    action: &str,
    reason: &str,
    diff: Value,
) {
    let id = Uuid::new_v4().to_string();
    let _ = sqlx::query(
        "INSERT INTO audit_events
         (id, actor_id, actor_name, actor_role, branch_id, session_ref, entity_type, entity_id,
          linked_ids_json, action, reason, redacted_diff_json, correlation_id, created_at)
         VALUES (?, NULL, 'system', 'system', NULL, 'sys', ?, ?, '[]', ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(entity_type)
    .bind(entity_id)
    .bind(action)
    .bind(reason)
    .bind(serde_json::to_string(&diff).unwrap_or_else(|_| "{}".to_string()))
    .bind(Uuid::new_v4().to_string())
    .bind(now_utc_rfc3339())
    .execute(pool)
    .await;
}

pub struct SecurityDenialEntry {
    pub actor_id: Option<String>,
    pub actor_role: String,
    pub branch_id: Option<String>,
    pub endpoint: String,
    pub error_code: String,
    pub safe_reason: String,
    pub correlation_id: String,
}

pub async fn log_security_denial(pool: &SqlitePool, entry: SecurityDenialEntry) {
    let id = Uuid::new_v4().to_string();
    let _ = sqlx::query(
        "INSERT INTO security_denials
         (id, actor_id, actor_role, branch_id, endpoint, error_code, safe_reason, correlation_id, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&entry.actor_id)
    .bind(&entry.actor_role)
    .bind(&entry.branch_id)
    .bind(&entry.endpoint)
    .bind(&entry.error_code)
    .bind(&entry.safe_reason)
    .bind(&entry.correlation_id)
    .bind(now_utc_rfc3339())
    .execute(pool)
    .await;
}

/// Emits a scoped change feed entry for the future Android client.
/// Never include clinical text in operational sync entries.
pub async fn record_sync_change_tx(
    tx: &mut Transaction<'_, Sqlite>,
    entity_type: &str,
    entity_id: &str,
    branch_id: &str,
    op: &str,
    version: i64,
    sensitivity: &str,
    payload: Value,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO sync_changes (entity_type, entity_id, branch_id, op, version, sensitivity, payload_json, changed_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(entity_type)
    .bind(entity_id)
    .bind(branch_id)
    .bind(op)
    .bind(version)
    .bind(sensitivity)
    .bind(serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string()))
    .bind(now_utc_rfc3339())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceNode {
    pub node_type: String,
    pub id: String,
    pub label: String,
    pub subtitle: String,
    pub timestamp: String,
    pub actor: String,
    pub status: String,
    pub restricted: bool,
    pub meta: Value,
}

/// Bidirectional Trace resolver enforcing field-level privacy at every hop.
pub async fn build_trace(
    pool: &SqlitePool,
    auth: &AuthContext,
    entity_type: &str,
    entity_id: &str,
) -> ApiResult<Value> {
    let can_clinical = auth.has_clinical_read();
    let mut nodes: Vec<TraceNode> = Vec::new();
    let mut patient_id_opt: Option<String> = None;
    let mut invoice_id_opt: Option<String> = None;
    let mut plan_id_opt: Option<String> = None;
    let mut appointment_id_opt: Option<String> = None;
    let mut note_id_opt: Option<String> = None;

    match entity_type {
        "invoice" => {
            let row: Option<(String, String, String, String, i64, i64, String, String, String)> = sqlx::query_as(
                "SELECT i.id, i.invoice_number, i.patient_id, i.invoice_date, i.total_paise, i.balance_paise,
                        i.status, u.full_name, i.created_at
                 FROM invoices i JOIN users u ON u.id = i.created_by WHERE i.id = ?",
            )
            .bind(entity_id)
            .fetch_optional(pool)
            .await?;
            if let Some((id, num, pid, date, total, bal, status, actor, ts)) = row {
                patient_id_opt = Some(pid);
                invoice_id_opt = Some(id.clone());
                nodes.push(TraceNode {
                    node_type: "invoice".into(),
                    id,
                    label: num,
                    subtitle: format!("Invoice date {date} · Total ₹{:.2} · Due ₹{:.2}", total as f64 / 100.0, bal as f64 / 100.0),
                    timestamp: ts,
                    actor,
                    status,
                    restricted: false,
                    meta: json!({ "total_paise": total, "balance_paise": bal }),
                });
            }
        }
        "receipt" => {
            let row: Option<(String, String, String, Option<String>, i64, String, String, String, String)> = sqlx::query_as(
                "SELECT r.id, r.receipt_number, r.patient_id, r.invoice_id, r.amount_paise,
                        r.receipt_type, r.payment_mode, u.full_name, r.created_at
                 FROM receipts r JOIN users u ON u.id = r.received_by WHERE r.id = ?",
            )
            .bind(entity_id)
            .fetch_optional(pool)
            .await?;
            if let Some((id, num, pid, inv, amt, rtype, mode, actor, ts)) = row {
                patient_id_opt = Some(pid);
                invoice_id_opt = inv;
                nodes.push(TraceNode {
                    node_type: "receipt".into(),
                    id,
                    label: num,
                    subtitle: format!("{rtype} · {mode} · ₹{:.2}", amt as f64 / 100.0),
                    timestamp: ts,
                    actor,
                    status: "posted".into(),
                    restricted: false,
                    meta: json!({ "amount_paise": amt, "payment_mode": mode }),
                });
            }
        }
        "appointment" => {
            let row: Option<(String, String, String, String, String, String, String, String)> = sqlx::query_as(
                "SELECT a.id, a.patient_id, a.appt_date, a.start_time, a.end_time, a.status, u.full_name, a.created_at
                 FROM appointments a JOIN users u ON u.id = a.dentist_id WHERE a.id = ?",
            )
            .bind(entity_id)
            .fetch_optional(pool)
            .await?;
            if let Some((id, pid, date, start, end, status, actor, ts)) = row {
                patient_id_opt = Some(pid);
                appointment_id_opt = Some(id.clone());
                nodes.push(TraceNode {
                    node_type: "appointment".into(),
                    id,
                    label: format!("Visit {date} {start}–{end}"),
                    subtitle: format!("Provider: {actor}"),
                    timestamp: ts,
                    actor,
                    status,
                    restricted: false,
                    meta: json!({ "date": date, "start_time": start, "end_time": end }),
                });
            }
        }
        "clinical_note" => {
            let row: Option<(String, String, Option<String>, String, String, String, String)> = sqlx::query_as(
                "SELECT n.id, n.patient_id, n.appointment_id, n.note_type, n.status, u.full_name, n.created_at
                 FROM clinical_notes n JOIN users u ON u.id = n.author_id WHERE n.id = ?",
            )
            .bind(entity_id)
            .fetch_optional(pool)
            .await?;
            if let Some((id, pid, appt, ntype, status, actor, ts)) = row {
                patient_id_opt = Some(pid);
                appointment_id_opt = appt;
                note_id_opt = Some(id.clone());
                nodes.push(TraceNode {
                    node_type: "clinical_note".into(),
                    id,
                    label: format!("Clinical note ({ntype})"),
                    subtitle: if can_clinical {
                        format!("Author: {actor} · Status: {status}")
                    } else {
                        "Clinical content restricted to authorized clinicians".into()
                    },
                    timestamp: ts,
                    actor,
                    status,
                    restricted: !can_clinical,
                    meta: json!({}),
                });
            }
        }
        "treatment_plan" => {
            let row: Option<(String, String, String, String, i64, String, String, String)> = sqlx::query_as(
                "SELECT tp.id, tp.plan_number, tp.patient_id, tp.title, tp.plan_version, tp.status, u.full_name, tp.created_at
                 FROM treatment_plans tp JOIN users u ON u.id = tp.created_by WHERE tp.id = ?",
            )
            .bind(entity_id)
            .fetch_optional(pool)
            .await?;
            if let Some((id, num, pid, title, ver, status, actor, ts)) = row {
                patient_id_opt = Some(pid);
                plan_id_opt = Some(id.clone());
                nodes.push(TraceNode {
                    node_type: "treatment_plan".into(),
                    id,
                    label: format!("{num} (v{ver})"),
                    subtitle: if can_clinical { title } else { "Plan details restricted".into() },
                    timestamp: ts,
                    actor,
                    status,
                    restricted: !can_clinical,
                    meta: json!({ "plan_version": ver }),
                });
            }
        }
        "lab_case" => {
            let row: Option<(String, String, String, Option<String>, Option<String>, String, String, String, String)> = sqlx::query_as(
                "SELECT l.id, l.case_number, l.patient_id, l.plan_id, l.linked_appointment_id, l.tooth_fdi, l.status, u.full_name, l.created_at
                 FROM lab_cases l JOIN users u ON u.id = l.created_by WHERE l.id = ?",
            )
            .bind(entity_id)
            .fetch_optional(pool)
            .await?;
            if let Some((id, num, pid, plan, appt, tooth, status, actor, ts)) = row {
                patient_id_opt = Some(pid);
                plan_id_opt = plan;
                appointment_id_opt = appt;
                nodes.push(TraceNode {
                    node_type: "lab_case".into(),
                    id,
                    label: num,
                    subtitle: format!("Tooth {tooth} · Status: {status}"),
                    timestamp: ts,
                    actor,
                    status,
                    restricted: false,
                    meta: json!({ "tooth_fdi": tooth }),
                });
            }
        }
        "patient" => {
            patient_id_opt = Some(entity_id.to_string());
        }
        _ => {}
    }

    // Expand linked records safely
    if let Some(ref inv_id) = invoice_id_opt {
        let items: Vec<(String, Option<String>, String, String, Option<String>)> = sqlx::query_as(
            "SELECT id, plan_item_id, tooth_label, description, appointment_id FROM invoice_items WHERE invoice_id = ?",
        )
        .bind(inv_id)
        .fetch_all(pool)
        .await?;
        for (_iid, plan_item_opt, tooth, desc, appt_opt) in items {
            if appointment_id_opt.is_none() {
                appointment_id_opt = appt_opt;
            }
            if let Some(pi_id) = plan_item_opt {
                let pi_row: Option<(String, String, String, Option<String>, String, String)> = sqlx::query_as(
                    "SELECT tpi.plan_id, tpi.procedure_name, tpi.tooth_fdi, tpi.completed_note_id, tpi.work_status, tpi.created_at
                     FROM treatment_plan_items tpi WHERE tpi.id = ?",
                )
                .bind(&pi_id)
                .fetch_optional(pool)
                .await?;
                if let Some((pid, pname, fdi, n_opt, wstatus, ts)) = pi_row {
                    plan_id_opt = Some(pid);
                    if n_opt.is_some() {
                        note_id_opt = n_opt.clone();
                    }
                    nodes.push(TraceNode {
                        node_type: "plan_item".into(),
                        id: pi_id,
                        label: if can_clinical { format!("{pname} (Tooth {fdi})") } else { format!("Billed item ({desc})") },
                        subtitle: if can_clinical { format!("Work status: {wstatus}") } else { format!("Ref tooth: {tooth}") },
                        timestamp: ts,
                        actor: "".into(),
                        status: wstatus,
                        restricted: !can_clinical,
                        meta: json!({ "tooth_fdi": if can_clinical { fdi } else { tooth } }),
                    });
                }
            }
        }
        // Receipts & allocations
        let allocs: Vec<(String, String, i64, String, String)> = sqlx::query_as(
            "SELECT r.id, r.receipt_number, aa.amount_paise, u.full_name, aa.allocated_at
             FROM advance_allocations aa
             JOIN receipts r ON r.id = aa.receipt_id
             JOIN users u ON u.id = aa.allocated_by
             WHERE aa.invoice_id = ?",
        )
        .bind(inv_id)
        .fetch_all(pool)
        .await?;
        for (rid, rnum, amt, actor, ts) in allocs {
            nodes.push(TraceNode {
                node_type: "advance_allocation".into(),
                id: rid,
                label: format!("Advance {rnum}"),
                subtitle: format!("Allocated ₹{:.2}", amt as f64 / 100.0),
                timestamp: ts,
                actor,
                status: "allocated".into(),
                restricted: false,
                meta: json!({ "amount_paise": amt }),
            });
        }
        let direct_rcpts: Vec<(String, String, i64, String, String, String)> = sqlx::query_as(
            "SELECT r.id, r.receipt_number, r.amount_paise, r.payment_mode, u.full_name, r.created_at
             FROM receipts r JOIN users u ON u.id = r.received_by
             WHERE r.invoice_id = ?",
        )
        .bind(inv_id)
        .fetch_all(pool)
        .await?;
        for (rid, rnum, amt, mode, actor, ts) in direct_rcpts {
            if !nodes.iter().any(|n| n.id == rid && n.node_type == "receipt") {
                nodes.push(TraceNode {
                    node_type: "receipt".into(),
                    id: rid,
                    label: rnum,
                    subtitle: format!("Payment ({mode}) · ₹{:.2}", amt as f64 / 100.0),
                    timestamp: ts,
                    actor,
                    status: "collected".into(),
                    restricted: false,
                    meta: json!({ "amount_paise": amt, "mode": mode }),
                });
            }
        }
    }

    if let Some(ref pid) = patient_id_opt {
        let pat: Option<(String, String, String, String)> = sqlx::query_as(
            "SELECT id, patient_number, full_name, created_at FROM patients WHERE id = ?",
        )
        .bind(pid)
        .fetch_optional(pool)
        .await?;
        if let Some((id, pnum, pname, ts)) = pat {
            nodes.insert(0, TraceNode {
                node_type: "patient".into(),
                id,
                label: format!("{pname} ({pnum})"),
                subtitle: "Patient identity record".into(),
                timestamp: ts,
                actor: "".into(),
                status: "active".into(),
                restricted: false,
                meta: json!({ "patient_number": pnum }),
            });
        }
    }

    if let Some(ref pl_id) = plan_id_opt {
        let consents: Vec<(String, String, i64, String, String, String)> = sqlx::query_as(
            "SELECT c.id, c.template_title, COALESCE(c.plan_version, 1), c.signer_name, c.status, c.recorded_at
             FROM patient_consents c WHERE c.plan_id = ?",
        )
        .bind(pl_id)
        .fetch_all(pool)
        .await?;
        for (cid, title, pver, signer, status, ts) in consents {
            nodes.push(TraceNode {
                node_type: "consent".into(),
                id: cid,
                label: if can_clinical { format!("Consent: {title}") } else { "Informed consent record".into() },
                subtitle: format!("Plan v{pver} · Signed by {signer}"),
                timestamp: ts,
                actor: signer,
                status,
                restricted: !can_clinical,
                meta: json!({ "plan_version": pver }),
            });
        }
    }

    if let Some(ref nid) = note_id_opt {
        let note_row: Option<(String, String, String, String, Option<String>, String)> = sqlx::query_as(
            "SELECT n.id, n.note_type, n.teeth_involved, n.status, n.signed_at, u.full_name
             FROM clinical_notes n JOIN users u ON u.id = n.author_id WHERE n.id = ?",
        )
        .bind(nid)
        .fetch_optional(pool)
        .await?;
        if let Some((id, ntype, teeth, status, sat, actor)) = note_row {
            if !nodes.iter().any(|n| n.id == id && n.node_type == "clinical_note") {
                nodes.push(TraceNode {
                    node_type: "clinical_note".into(),
                    id: id.clone(),
                    label: if can_clinical { format!("Signed {ntype} note · Tooth {teeth}") } else { "Clinical note (restricted)".into() },
                    subtitle: if can_clinical { format!("Author: {actor} · Status: {status}") } else { "Restricted to clinical staff".into() },
                    timestamp: sat.unwrap_or_default(),
                    actor,
                    status,
                    restricted: !can_clinical,
                    meta: json!({}),
                });
            }
            // Addenda linked to this note
            let addenda: Vec<(String, String, String, String)> = sqlx::query_as(
                "SELECT n.id, n.addendum_reason, u.full_name, COALESCE(n.signed_at, n.created_at)
                 FROM clinical_notes n JOIN users u ON u.id = n.author_id WHERE n.parent_note_id = ?",
            )
            .bind(&id)
            .fetch_all(pool)
            .await?;
            for (aid, areason, aactor, ats) in addenda {
                nodes.push(TraceNode {
                    node_type: "addendum".into(),
                    id: aid,
                    label: if can_clinical { format!("Linked addendum: {areason}") } else { "Linked amendment (restricted)".into() },
                    subtitle: if can_clinical { format!("Signed by {aactor}") } else { "Restricted to clinical staff".into() },
                    timestamp: ats,
                    actor: aactor,
                    status: "signed".into(),
                    restricted: !can_clinical,
                    meta: json!({}),
                });
            }
        }
    }

    // Audit trail entries for this entity & any discovered nodes
    let mut audit_ids = vec![entity_id.to_string()];
    for n in &nodes {
        if n.node_type != "patient" && !audit_ids.contains(&n.id) {
            audit_ids.push(n.id.clone());
        }
    }

    let placeholders = audit_ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
    let sql = format!(
        "SELECT id, actor_name, actor_role, entity_type, entity_id, action, reason, redacted_diff_json, created_at
         FROM audit_events WHERE entity_id IN ({placeholders}) ORDER BY created_at ASC LIMIT 60"
    );
    let mut q = sqlx::query_as::<_, (String, String, String, String, String, String, String, String, String)>(&sql);
    for aid in &audit_ids {
        q = q.bind(aid);
    }
    let audit_rows = q.fetch_all(pool).await.unwrap_or_default();
    let audit_events: Vec<Value> = audit_rows
        .into_iter()
        .map(|(id, actor_name, actor_role, etype, eid, action, reason, diff, created_at)| {
            json!({
                "id": id,
                "actor_name": actor_name,
                "actor_role": actor_role,
                "entity_type": etype,
                "entity_id": eid,
                "action": action,
                "reason": reason,
                "redacted_diff": serde_json::from_str::<Value>(&diff).unwrap_or(json!({})),
                "created_at": created_at,
            })
        })
        .collect();

    Ok(json!({
        "root_entity_type": entity_type,
        "root_entity_id": entity_id,
        "clinical_visibility": can_clinical,
        "nodes": nodes,
        "audit_events": audit_events,
        "note": if !can_clinical { "Clinical record contents are hidden for your role." } else { "" }
    }))
}
