use crate::audit::{log_audit_tx, record_sync_change_tx, AuditEntry};
use crate::auth::{authenticate_request, extract_idempotency_key, sha256_hex};
use crate::domain::dates::{add_minutes_hhmm, day_of_week_mon0, now_utc_rfc3339, today_ist_str};
use crate::errors::{ApiResult, AppError};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{Duration, NaiveDate};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct ScheduleQuery {
    pub date: Option<String>,
    pub branch_id: Option<String>,
}

pub async fn get_schedule(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ScheduleQuery>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    let branch_id = q.branch_id.unwrap_or_else(|| auth.active_branch_id.clone());
    auth.require_branch(&pool, &branch_id, "GET /api/v1/appointments/schedule").await?;
    let date = q.date.unwrap_or_else(today_ist_str);

    let chairs: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT id, code, name, description FROM chairs WHERE branch_id = ? AND active = 1 ORDER BY display_order ASC",
    )
    .bind(&branch_id)
    .fetch_all(&pool)
    .await?;

    let dentists: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT DISTINCT u.id, u.full_name, u.speciality FROM users u
         LEFT JOIN user_branches ub ON ub.user_id = u.id
         WHERE u.is_practitioner = 1 AND u.active = 1
           AND (u.all_branches_access = 1 OR u.default_branch_id = ? OR ub.branch_id = ?)
         ORDER BY u.full_name ASC",
    )
    .bind(&branch_id)
    .bind(&branch_id)
    .fetch_all(&pool)
    .await?;

    // Operational fields ONLY — never include clinical notes or detailed allergies in schedule response!
    #[derive(sqlx::FromRow)]
    struct ApptRow {
        id: String,
        patient_id: String,
        patient_number: String,
        patient_name: String,
        dentist_id: String,
        dentist_name: String,
        chair_id: String,
        chair_name: String,
        start_time: String,
        end_time: String,
        duration_minutes: i64,
        reason: String,
        source: String,
        status: String,
        token_number: String,
        arrived_at: Option<String>,
        seated_at: Option<String>,
        checked_out_at: Option<String>,
        version: i64,
        has_medical_alert: i64,
    }
    let appts: Vec<ApptRow> = sqlx::query_as(
        "SELECT a.id, a.patient_id, p.patient_number, p.full_name AS patient_name, a.dentist_id, u.full_name AS dentist_name,
                a.chair_id, c.name AS chair_name, a.start_time, a.end_time, a.duration_minutes,
                a.reason, a.source, a.status, a.token_number, a.arrived_at, a.seated_at, a.checked_out_at,
                a.version, p.has_medical_alert
         FROM appointments a
         JOIN patients p ON p.id = a.patient_id
         JOIN users u ON u.id = a.dentist_id
         JOIN chairs c ON c.id = a.chair_id
         WHERE a.branch_id = ? AND a.appt_date = ?
         ORDER BY a.start_time ASC",
    )
    .bind(&branch_id)
    .bind(&date)
    .fetch_all(&pool)
    .await?;

    // Check overdue lab alerts per appointment (if lab module has linked records — safe operational indicator only!)
    let lab_flags: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT linked_appointment_id, case_number, due_date FROM lab_cases
         WHERE branch_id = ? AND linked_appointment_id IS NOT NULL AND status NOT IN ('received','delivered','cancelled') AND due_date < ?",
    )
    .bind(&branch_id)
    .bind(&date)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();
    let mut lab_map = std::collections::HashMap::new();
    for (aid, cnum, due) in lab_flags {
        lab_map.insert(aid, json!({ "case_number": cnum, "due_date": due }));
    }

    let waitlist: Vec<(String, String, String, String, Option<String>, String, i64, String, String)> = sqlx::query_as(
        "SELECT w.id, w.patient_id, p.patient_number, p.full_name, w.preferred_dentist_id,
                w.preferred_time_window, w.duration_minutes, w.reason, w.priority
         FROM waitlist_entries w JOIN patients p ON p.id = w.patient_id
         WHERE w.branch_id = ? AND w.status = 'waiting' ORDER BY CASE WHEN w.priority='urgent' THEN 0 ELSE 1 END, w.created_at ASC",
    )
    .bind(&branch_id)
    .fetch_all(&pool)
    .await?;

    let dow = day_of_week_mon0(&date).unwrap_or(0);
    let hours: Option<(i64, String, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT is_open, open_time, close_time, break_start, break_end FROM clinic_hours WHERE branch_id = ? AND day_of_week = ?",
    )
    .bind(&branch_id)
    .bind(dow)
    .fetch_optional(&pool)
    .await?;

    Ok(Json(json!({
        "date": date,
        "branch_id": branch_id,
        "clinic_hours": hours.map(|h| json!({
            "is_open": h.0 == 1, "open_time": h.1, "close_time": h.2, "break_start": h.3, "break_end": h.4
        })),
        "chairs": chairs.into_iter().map(|(id, code, name, desc)| json!({
            "id": id, "code": code, "name": name, "description": desc
        })).collect::<Vec<_>>(),
        "dentists": dentists.into_iter().map(|(id, name, spec)| json!({
            "id": id, "full_name": name, "speciality": spec
        })).collect::<Vec<_>>(),
        "appointments": appts.into_iter().map(|a| json!({
            "id": a.id, "patient_id": a.patient_id, "patient_number": a.patient_number, "patient_name": a.patient_name,
            "dentist_id": a.dentist_id, "dentist_name": a.dentist_name, "chair_id": a.chair_id, "chair_name": a.chair_name,
            "start_time": a.start_time, "end_time": a.end_time, "duration_minutes": a.duration_minutes,
            "reason": a.reason, "source": a.source, "status": a.status, "token_number": a.token_number,
            "arrived_at": a.arrived_at, "seated_at": a.seated_at, "checked_out_at": a.checked_out_at,
            "version": a.version, "has_alert_flag": a.has_medical_alert == 1,
            "overdue_lab_case": lab_map.get(&a.id).cloned().unwrap_or(Value::Null),
        })).collect::<Vec<_>>(),
        "waitlist": waitlist.into_iter().map(|w| json!({
            "id": w.0, "patient_id": w.1, "patient_number": w.2, "patient_name": w.3,
            "preferred_dentist_id": w.4, "preferred_time_window": w.5,
            "duration_minutes": w.6, "reason": w.7, "priority": w.8
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct CreateAppointmentReq {
    pub branch_id: Option<String>,
    pub patient_id: String,
    pub dentist_id: String,
    pub chair_id: String,
    pub procedure_id: Option<String>,
    pub appt_date: String,
    pub start_time: String,
    #[serde(default = "default_dur")]
    pub duration_minutes: i64,
    #[serde(default)]
    pub reason: String,
    #[serde(default = "default_source")]
    pub source: String,
    #[serde(default)]
    pub repeat_weeks: i64,
    pub waitlist_entry_id: Option<String>,
    pub linked_plan_stage_id: Option<String>,
}
fn default_dur() -> i64 { 30 }
fn default_source() -> String { "booked".into() }

async fn find_free_alternatives(
    pool: &sqlx::SqlitePool,
    branch_id: &str,
    date: &str,
    dentist_id: &str,
    preferred_chair_id: &str,
    start_time: &str,
    duration: i64,
) -> Vec<Value> {
    let mut alts = Vec::new();
    let chairs: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, name FROM chairs WHERE branch_id = ? AND active = 1 ORDER BY display_order ASC",
    )
    .bind(branch_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let end_time = match add_minutes_hhmm(start_time, duration) {
        Some(e) => e,
        None => return alts,
    };

    // 1. Other free chairs at the same time
    for (cid, cname) in &chairs {
        if cid == preferred_chair_id {
            continue;
        }
        let clash: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM appointments
             WHERE chair_id = ? AND appt_date = ? AND status NOT IN ('cancelled','no_show')
               AND start_time < ? AND end_time > ?",
        )
        .bind(cid)
        .bind(date)
        .bind(&end_time)
        .bind(start_time)
        .fetch_one(pool)
        .await
        .unwrap_or(1);
        let d_clash: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM appointments
             WHERE dentist_id = ? AND appt_date = ? AND status NOT IN ('cancelled','no_show')
               AND start_time < ? AND end_time > ?",
        )
        .bind(dentist_id)
        .bind(date)
        .bind(&end_time)
        .bind(start_time)
        .fetch_one(pool)
        .await
        .unwrap_or(1);
        if clash == 0 && d_clash == 0 {
            alts.push(json!({
                "kind": "other_chair",
                "chair_id": cid,
                "chair_name": cname,
                "start_time": start_time,
                "end_time": end_time,
                "label": format!("{cname} at {start_time}–{end_time}")
            }));
        }
    }

    // 2. Next genuinely free slots on the same chair & dentist
    let mut candidate_start = start_time.to_string();
    for _ in 0..8 {
        candidate_start = match add_minutes_hhmm(&candidate_start, 30) {
            Some(s) if s.as_str() < "19:30" => s,
            _ => break,
        };
        let candidate_end = match add_minutes_hhmm(&candidate_start, duration) {
            Some(e) if e.as_str() <= "20:00" => e,
            _ => break,
        };
        let busy: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM appointments
             WHERE appt_date = ? AND status NOT IN ('cancelled','no_show')
               AND (chair_id = ? OR dentist_id = ?)
               AND start_time < ? AND end_time > ?",
        )
        .bind(date)
        .bind(preferred_chair_id)
        .bind(dentist_id)
        .bind(&candidate_end)
        .bind(&candidate_start)
        .fetch_one(pool)
        .await
        .unwrap_or(1);
        if busy == 0 {
            alts.push(json!({
                "kind": "later_slot",
                "chair_id": preferred_chair_id,
                "start_time": candidate_start,
                "end_time": candidate_end,
                "label": format!("{candidate_start}–{candidate_end}")
            }));
            if alts.len() >= 4 {
                break;
            }
        }
    }
    alts
}

async fn validate_booking_rules(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    pool_for_alts: &sqlx::SqlitePool,
    branch_id: &str,
    patient_id: &str,
    dentist_id: &str,
    chair_id: &str,
    date: &str,
    start_time: &str,
    end_time: &str,
    duration: i64,
    exclude_appt_id: Option<&str>,
) -> ApiResult<()> {
    // Check clinic hours
    let dow = day_of_week_mon0(date)
        .ok_or_else(|| AppError::validation("appt_date", "Enter a valid date (YYYY-MM-DD)."))?;
    let hours: Option<(i64, String, String)> = sqlx::query_as(
        "SELECT is_open, open_time, close_time FROM clinic_hours WHERE branch_id = ? AND day_of_week = ?",
    )
    .bind(branch_id)
    .bind(dow)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some((is_open, open_t, close_t)) = hours {
        if is_open != 1 {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "APPT_OUTSIDE_HOURS",
                "Clinic is closed on the selected day.",
            )
            .with_field("appt_date"));
        }
        if start_time < open_t.as_str() || end_time > close_t.as_str() {
            return Err(AppError::new(
                StatusCode::BAD_REQUEST,
                "APPT_OUTSIDE_HOURS",
                format!("Slot {start_time}–{end_time} is outside clinic hours ({open_t}–{close_t})."),
            )
            .with_field("start_time"));
        }
    }

    // Check dentist leave
    let on_leave: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM staff_leave WHERE user_id = ? AND approved = 1 AND start_date <= ? AND end_date >= ?
         AND (start_time IS NULL OR (start_time < ? AND end_time > ?))",
    )
    .bind(dentist_id)
    .bind(date)
    .bind(date)
    .bind(end_time)
    .bind(start_time)
    .fetch_one(&mut **tx)
    .await
    .unwrap_or(0);
    if on_leave > 0 {
        return Err(AppError::conflict(
            "APPT_DENTIST_ON_LEAVE",
            "The selected dentist is marked on leave during this slot.",
        )
        .with_field("dentist_id"));
    }

    let excl = exclude_appt_id.unwrap_or("");

    // 1. Chair overlap check inside write transaction
    let chair_clash: Option<(String, String, String)> = sqlx::query_as(
        "SELECT c.name, a.start_time, a.end_time FROM appointments a
         JOIN chairs c ON c.id = a.chair_id
         WHERE a.chair_id = ? AND a.appt_date = ? AND a.id <> ?
           AND a.status NOT IN ('cancelled', 'no_show')
           AND a.start_time < ? AND a.end_time > ?
         LIMIT 1",
    )
    .bind(chair_id)
    .bind(date)
    .bind(excl)
    .bind(end_time)
    .bind(start_time)
    .fetch_optional(&mut **tx)
    .await?;

    if let Some((chair_name, occ_start, occ_end)) = chair_clash {
        let alts = find_free_alternatives(pool_for_alts, branch_id, date, dentist_id, chair_id, start_time, duration).await;
        let next_hint = alts
            .iter()
            .find(|a| a["kind"] == "later_slot")
            .and_then(|a| a["start_time"].as_str())
            .unwrap_or(&occ_end);
        let msg = format!("{chair_name} is occupied from {occ_start} to {occ_end}. Choose {next_hint} or see available chairs.");
        return Err(AppError::conflict("APPT_CONFLICT_CHAIR", msg)
            .with_field("start_time")
            .with_context(json!({
                "occupied_chair": chair_name,
                "occupied_from": occ_start,
                "occupied_to": occ_end,
                "alternatives": alts
            })));
    }

    // 2. Dentist overlap check
    let dentist_clash: Option<(String, String, String)> = sqlx::query_as(
        "SELECT u.full_name, a.start_time, a.end_time FROM appointments a
         JOIN users u ON u.id = a.dentist_id
         WHERE a.dentist_id = ? AND a.appt_date = ? AND a.id <> ?
           AND a.status NOT IN ('cancelled', 'no_show')
           AND a.start_time < ? AND a.end_time > ?
         LIMIT 1",
    )
    .bind(dentist_id)
    .bind(date)
    .bind(excl)
    .bind(end_time)
    .bind(start_time)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some((dname, occ_s, occ_e)) = dentist_clash {
        let alts = find_free_alternatives(pool_for_alts, branch_id, date, dentist_id, chair_id, start_time, duration).await;
        return Err(AppError::conflict(
            "APPT_CONFLICT_DENTIST",
            format!("{dname} is already booked from {occ_s} to {occ_e}. Choose another slot or dentist."),
        )
        .with_field("dentist_id")
        .with_context(json!({ "alternatives": alts })));
    }

    // 3. Patient overlap check
    let pat_clash: Option<(String, String)> = sqlx::query_as(
        "SELECT start_time, end_time FROM appointments
         WHERE patient_id = ? AND appt_date = ? AND id <> ?
           AND status NOT IN ('cancelled', 'no_show')
           AND start_time < ? AND end_time > ?
         LIMIT 1",
    )
    .bind(patient_id)
    .bind(date)
    .bind(excl)
    .bind(end_time)
    .bind(start_time)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some((occ_s, occ_e)) = pat_clash {
        return Err(AppError::conflict(
            "APPT_CONFLICT_PATIENT",
            format!("This patient already has an appointment from {occ_s} to {occ_e}."),
        )
        .with_field("patient_id"));
    }

    Ok(())
}

pub async fn create_appointment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateAppointmentReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    auth.require_role(&pool, &["receptionist", "dentist", "assistant", "clinic_owner", "billing"], "POST /api/v1/appointments").await?;

    let branch_id = req.branch_id.clone().unwrap_or_else(|| auth.active_branch_id.clone());
    auth.require_branch(&pool, &branch_id, "POST /api/v1/appointments").await?;

    if !(5..=360).contains(&req.duration_minutes) {
        return Err(AppError::validation("duration_minutes", "Duration must be between 5 and 360 minutes."));
    }
    let end_time = add_minutes_hhmm(&req.start_time, req.duration_minutes)
        .ok_or_else(|| AppError::validation("start_time", "Enter a valid start time (HH:MM)."))?;

    let idem_key = extract_idempotency_key(&headers);
    let payload_hash = sha256_hex(&format!(
        "{}|{}|{}|{}|{}|{}|{}",
        branch_id, req.patient_id, req.dentist_id, req.chair_id, req.appt_date, req.start_time, req.duration_minutes
    ));

    // Use BEGIN IMMEDIATE via raw query so concurrent SQLite writers serialize cleanly!
    let mut conn = pool.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await.map_err(|e| {
        AppError::from(e)
    })?;
    let mut tx_active = true;

    let result: ApiResult<(StatusCode, Json<Value>)> = (async {
        if let Some(ref k) = idem_key {
            let row: Option<(String, String, String, i64, String)> = sqlx::query_as(
                "SELECT user_id, endpoint, payload_hash, status_code, response_json FROM idempotency_keys WHERE idempotency_key = ?",
            )
            .bind(k)
            .fetch_optional(&mut *conn)
            .await?;
            if let Some((ou, oe, oh, sc, rj)) = row {
                if ou != auth.user_id || oe != "POST /api/v1/appointments" || oh != payload_hash {
                    return Err(AppError::conflict("IDEMPOTENCY_CONFLICT", "Idempotency key reused with different payload."));
                }
                let val: Value = serde_json::from_str(&rj).unwrap_or(json!({}));
                return Ok((StatusCode::from_u16(sc as u16).unwrap_or(StatusCode::OK), Json(val)));
            }
        }

        // Validate rules inside the exclusive write lock
        let base_date = NaiveDate::parse_from_str(&req.appt_date, "%Y-%m-%d")
            .map_err(|_| AppError::validation("appt_date", "Enter date as YYYY-MM-DD."))?;
        let weeks = req.repeat_weeks.clamp(0, 12);
        let rec_group = if weeks > 0 { Some(Uuid::new_v4().to_string()) } else { None };
        let chair_code: String = sqlx::query_scalar("SELECT code FROM chairs WHERE id = ?")
            .bind(&req.chair_id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or_else(|| AppError::not_found("Chair"))?;

        let now = now_utc_rfc3339();
        let mut created_ids = Vec::new();
        for w in 0..=weeks {
            let target_date = (base_date + Duration::days(w * 7)).format("%Y-%m-%d").to_string();
            // Inline conflict checks using &mut *conn
            let dow = day_of_week_mon0(&target_date).unwrap_or(0);
            if let Some((is_open, open_t, close_t)) = sqlx::query_as::<_, (i64, String, String)>(
                "SELECT is_open, open_time, close_time FROM clinic_hours WHERE branch_id = ? AND day_of_week = ?",
            )
            .bind(&branch_id).bind(dow).fetch_optional(&mut *conn).await? {
                if is_open != 1 {
                    return Err(AppError::new(StatusCode::BAD_REQUEST, "APPT_OUTSIDE_HOURS", "Clinic is closed on the selected day."));
                }
                if req.start_time.as_str() < open_t.as_str() || end_time.as_str() > close_t.as_str() {
                    return Err(AppError::new(StatusCode::BAD_REQUEST, "APPT_OUTSIDE_HOURS", format!("Time must be within clinic hours ({open_t}–{close_t}).")));
                }
            }

            let on_leave: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM staff_leave WHERE user_id = ? AND approved = 1 AND start_date <= ? AND end_date >= ?
                 AND (start_time IS NULL OR (start_time < ? AND end_time > ?))",
            )
            .bind(&req.dentist_id).bind(&target_date).bind(&target_date).bind(&end_time).bind(&req.start_time)
            .fetch_one(&mut *conn).await.unwrap_or(0);
            if on_leave > 0 {
                return Err(AppError::conflict("APPT_DENTIST_ON_LEAVE", "Selected dentist is on leave during this slot."));
            }

            if let Some((chair_name, occ_s, occ_e)) = sqlx::query_as::<_, (String, String, String)>(
                "SELECT c.name, a.start_time, a.end_time FROM appointments a JOIN chairs c ON c.id = a.chair_id
                 WHERE a.chair_id = ? AND a.appt_date = ? AND a.status NOT IN ('cancelled','no_show')
                   AND a.start_time < ? AND a.end_time > ? LIMIT 1",
            )
            .bind(&req.chair_id).bind(&target_date).bind(&end_time).bind(&req.start_time)
            .fetch_optional(&mut *conn).await? {
                let alts = find_free_alternatives(&pool, &branch_id, &target_date, &req.dentist_id, &req.chair_id, &req.start_time, req.duration_minutes).await;
                let next_hint = alts.iter().find(|a| a["kind"] == "later_slot").and_then(|a| a["start_time"].as_str()).unwrap_or(&occ_e);
                return Err(AppError::conflict(
                    "APPT_CONFLICT_CHAIR",
                    format!("{chair_name} is occupied from {occ_s} to {occ_e}. Choose {next_hint} or see available chairs."),
                )
                .with_field("start_time")
                .with_context(json!({ "occupied_chair": chair_name, "occupied_from": occ_s, "occupied_to": occ_e, "alternatives": alts })));
            }

            if let Some((dname, occ_s, occ_e)) = sqlx::query_as::<_, (String, String, String)>(
                "SELECT u.full_name, a.start_time, a.end_time FROM appointments a JOIN users u ON u.id = a.dentist_id
                 WHERE a.dentist_id = ? AND a.appt_date = ? AND a.status NOT IN ('cancelled','no_show')
                   AND a.start_time < ? AND a.end_time > ? LIMIT 1",
            )
            .bind(&req.dentist_id).bind(&target_date).bind(&end_time).bind(&req.start_time)
            .fetch_optional(&mut *conn).await? {
                let alts = find_free_alternatives(&pool, &branch_id, &target_date, &req.dentist_id, &req.chair_id, &req.start_time, req.duration_minutes).await;
                return Err(AppError::conflict(
                    "APPT_CONFLICT_DENTIST",
                    format!("{dname} is already booked from {occ_s} to {occ_e}."),
                )
                .with_field("dentist_id")
                .with_context(json!({ "alternatives": alts })));
            }

            if let Some((occ_s, occ_e)) = sqlx::query_as::<_, (String, String)>(
                "SELECT start_time, end_time FROM appointments
                 WHERE patient_id = ? AND appt_date = ? AND status NOT IN ('cancelled','no_show')
                   AND start_time < ? AND end_time > ? LIMIT 1",
            )
            .bind(&req.patient_id).bind(&target_date).bind(&end_time).bind(&req.start_time)
            .fetch_optional(&mut *conn).await? {
                return Err(AppError::conflict(
                    "APPT_CONFLICT_PATIENT",
                    format!("Patient already has an appointment from {occ_s} to {occ_e}."),
                )
                .with_field("patient_id"));
            }

            let count_today: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM appointments WHERE chair_id = ? AND appt_date = ?")
                .bind(&req.chair_id).bind(&target_date).fetch_one(&mut *conn).await.unwrap_or(0);
            let token = format!("{chair_code}-{:02}", count_today + 1);
            let aid = Uuid::new_v4().to_string();

            sqlx::query(
                "INSERT INTO appointments (id, branch_id, patient_id, dentist_id, chair_id, procedure_id, appt_date, start_time, end_time, duration_minutes, reason, source, recurrence_group_id, status, token_number, linked_plan_stage_id, created_by, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'scheduled', ?, ?, ?, ?, ?)",
            )
            .bind(&aid).bind(&branch_id).bind(&req.patient_id).bind(&req.dentist_id).bind(&req.chair_id)
            .bind(&req.procedure_id).bind(&target_date).bind(&req.start_time).bind(&end_time).bind(req.duration_minutes)
            .bind(req.reason.trim()).bind(&req.source).bind(&rec_group).bind(&token).bind(&req.linked_plan_stage_id)
            .bind(&auth.user_id).bind(&now).bind(&now)
            .execute(&mut *conn).await?;

            // Audit & sync change (operational fields ONLY — no clinical notes!)
            sqlx::query(
                "INSERT INTO audit_events (id, actor_id, actor_name, actor_role, branch_id, session_ref, entity_type, entity_id, linked_ids_json, action, reason, redacted_diff_json, correlation_id, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, 'appointment', ?, ?, 'book', 'Booked appointment', ?, ?, ?)",
            )
            .bind(Uuid::new_v4().to_string()).bind(&auth.user_id).bind(&auth.full_name).bind(&auth.role).bind(&branch_id).bind(auth.session_ref())
            .bind(&aid).bind(serde_json::to_string(&vec![&req.patient_id]).unwrap_or_default())
            .bind(json!({ "date": target_date, "start": req.start_time, "end": end_time, "chair_id": req.chair_id }).to_string())
            .bind(&auth.correlation_id).bind(&now)
            .execute(&mut *conn).await?;

            sqlx::query(
                "INSERT INTO sync_changes (entity_type, entity_id, branch_id, op, version, sensitivity, payload_json, changed_at)
                 VALUES ('appointment', ?, ?, 'upsert', 1, 'operational', ?, ?)",
            )
            .bind(&aid).bind(&branch_id)
            .bind(json!({ "id": aid, "appt_date": target_date, "start_time": req.start_time, "end_time": end_time, "status": "scheduled", "token_number": token }).to_string())
            .bind(&now)
            .execute(&mut *conn).await?;

            created_ids.push((aid, token, target_date));
        }

        if let Some(ref wl_id) = req.waitlist_entry_id {
            if let Some((first_id, _, _)) = created_ids.first() {
                sqlx::query("UPDATE waitlist_entries SET status = 'booked', booked_appointment_id = ?, updated_at = ? WHERE id = ?")
                    .bind(first_id).bind(&now).bind(wl_id).execute(&mut *conn).await?;
            }
        }

        let resp_val = json!({
            "id": created_ids[0].0,
            "token_number": created_ids[0].1,
            "appt_date": created_ids[0].2,
            "start_time": req.start_time,
            "end_time": end_time,
            "created_count": created_ids.len(),
            "ids": created_ids.iter().map(|c| &c.0).collect::<Vec<_>>(),
        });

        if let Some(ref k) = idem_key {
            sqlx::query(
                "INSERT INTO idempotency_keys (idempotency_key, user_id, endpoint, payload_hash, status_code, response_json, entity_id, created_at)
                 VALUES (?, ?, 'POST /api/v1/appointments', ?, 201, ?, ?, ?)",
            )
            .bind(k).bind(&auth.user_id).bind(&payload_hash).bind(resp_val.to_string()).bind(&created_ids[0].0).bind(&now)
            .execute(&mut *conn).await?;
        }

        Ok((StatusCode::CREATED, Json(resp_val)))
    })
    .await;

    match result {
        Ok(ok) => {
            sqlx::query("COMMIT").execute(&mut *conn).await.ok();
            tx_active = false;
            let _ = tx_active;
            Ok(ok)
        }
        Err(err) => {
            if tx_active {
                sqlx::query("ROLLBACK").execute(&mut *conn).await.ok();
            }
            Err(err)
        }
    }
}

#[derive(Deserialize)]
pub struct MoveApptReq {
    pub appt_date: Option<String>,
    pub start_time: String,
    pub duration_minutes: Option<i64>,
    pub chair_id: Option<String>,
    pub dentist_id: Option<String>,
    pub version: i64,
}

pub async fn move_appointment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<MoveApptReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    let existing: (String, String, String, String, String, i64, i64) = sqlx::query_as(
        "SELECT branch_id, patient_id, dentist_id, chair_id, appt_date, duration_minutes, version FROM appointments WHERE id = ?",
    )
    .bind(&id)
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| AppError::not_found("Appointment"))?;

    auth.require_branch(&pool, &existing.0, "PATCH /api/v1/appointments/:id/move").await?;
    if existing.6 != req.version {
        return Err(AppError::conflict("STALE_VERSION", "This appointment was modified by another staff member. Refresh and retry."));
    }

    let new_date = req.appt_date.unwrap_or(existing.4);
    let new_chair = req.chair_id.unwrap_or(existing.3);
    let new_dentist = req.dentist_id.unwrap_or(existing.2);
    let new_dur = req.duration_minutes.unwrap_or(existing.5);
    let new_end = add_minutes_hhmm(&req.start_time, new_dur)
        .ok_or_else(|| AppError::validation("start_time", "Invalid start time."))?;

    let mut tx = pool.begin().await?;
    validate_booking_rules(&mut tx, &pool, &existing.0, &existing.1, &new_dentist, &new_chair, &new_date, &req.start_time, &new_end, new_dur, Some(&id)).await?;
    let now = now_utc_rfc3339();
    sqlx::query(
        "UPDATE appointments SET appt_date=?, start_time=?, end_time=?, duration_minutes=?, chair_id=?, dentist_id=?, version=version+1, updated_at=? WHERE id=? AND version=?",
    )
    .bind(&new_date).bind(&req.start_time).bind(&new_end).bind(new_dur).bind(&new_chair).bind(&new_dentist).bind(&now).bind(&id).bind(req.version)
    .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: Some(&existing.0),
        entity_type: "appointment",
        entity_id: &id,
        linked_ids: vec![existing.1],
        action: "reschedule",
        reason: "Moved appointment slot",
        redacted_diff: json!({ "date": new_date, "start": req.start_time, "end": new_end, "chair_id": new_chair }),
    }).await?;
    record_sync_change_tx(&mut tx, "appointment", &id, &existing.0, "upsert", req.version + 1, "operational", json!({
        "id": id, "appt_date": new_date, "start_time": req.start_time, "end_time": new_end
    })).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "version": req.version + 1, "start_time": req.start_time, "end_time": new_end })))
}

#[derive(Deserialize)]
pub struct StatusTransitionReq {
    pub status: String, // confirmed, arrived, in_chair, checked_out, cancelled, no_show
    #[serde(default)]
    pub reason: String,
    pub version: Option<i64>,
}

pub async fn transition_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<StatusTransitionReq>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    let allowed = ["scheduled", "confirmed", "arrived", "in_chair", "checked_out", "cancelled", "no_show"];
    if !allowed.contains(&req.status.as_str()) {
        return Err(AppError::validation("status", "Invalid appointment status."));
    }
    let row: (String, String, String, i64) = sqlx::query_as("SELECT branch_id, patient_id, status, version FROM appointments WHERE id = ?")
        .bind(&id).fetch_optional(&pool).await?.ok_or_else(|| AppError::not_found("Appointment"))?;
    auth.require_branch(&pool, &row.0, "PATCH /api/v1/appointments/:id/status").await?;
    if let Some(v) = req.version {
        if v != row.3 {
            return Err(AppError::conflict("STALE_VERSION", "Appointment updated elsewhere. Refresh and retry."));
        }
    }
    let now = now_utc_rfc3339();
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE appointments SET status = ?,
         arrived_at = CASE WHEN ? = 'arrived' AND arrived_at IS NULL THEN ? ELSE arrived_at END,
         seated_at = CASE WHEN ? = 'in_chair' AND seated_at IS NULL THEN ? ELSE seated_at END,
         checked_out_at = CASE WHEN ? = 'checked_out' AND checked_out_at IS NULL THEN ? ELSE checked_out_at END,
         cancellation_reason = CASE WHEN ? IN ('cancelled','no_show') THEN ? ELSE cancellation_reason END,
         version = version + 1, updated_at = ?
         WHERE id = ?",
    )
    .bind(&req.status).bind(&req.status).bind(&now).bind(&req.status).bind(&now)
    .bind(&req.status).bind(&now).bind(&req.status).bind(&req.reason).bind(&now).bind(&id)
    .execute(&mut *tx).await?;
    log_audit_tx(&mut tx, AuditEntry {
        auth: &auth,
        branch_id: Some(&row.0),
        entity_type: "appointment",
        entity_id: &id,
        linked_ids: vec![row.1],
        action: &format!("status_{}", req.status),
        reason: if req.reason.is_empty() { "Status updated" } else { &req.reason },
        redacted_diff: json!({ "from": row.2, "to": req.status }),
    }).await?;
    record_sync_change_tx(&mut tx, "appointment", &id, &row.0, "upsert", row.3 + 1, "operational", json!({
        "id": id, "status": req.status
    })).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "status": req.status, "version": row.3 + 1 })))
}

#[derive(Deserialize)]
pub struct WaitlistReq {
    pub patient_id: String,
    pub preferred_dentist_id: Option<String>,
    pub preferred_date: Option<String>,
    #[serde(default = "default_win")]
    pub preferred_time_window: String,
    #[serde(default = "default_dur")]
    pub duration_minutes: i64,
    #[serde(default)]
    pub reason: String,
    #[serde(default = "default_prio")]
    pub priority: String,
}
fn default_win() -> String { "any".into() }
fn default_prio() -> String { "normal".into() }

pub async fn add_waitlist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<WaitlistReq>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, true, false).await?;
    let id = Uuid::new_v4().to_string();
    let now = now_utc_rfc3339();
    sqlx::query(
        "INSERT INTO waitlist_entries (id, branch_id, patient_id, preferred_dentist_id, preferred_date, preferred_time_window, duration_minutes, reason, priority, status, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'waiting', ?, ?, ?)",
    )
    .bind(&id).bind(&auth.active_branch_id).bind(&req.patient_id).bind(&req.preferred_dentist_id)
    .bind(&req.preferred_date).bind(&req.preferred_time_window).bind(req.duration_minutes)
    .bind(&req.reason).bind(&req.priority).bind(&auth.user_id).bind(&now).bind(&now)
    .execute(&pool).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

/// Privacy-safe waiting display: tokens, initials, chair name, and status ONLY.
pub async fn waiting_display(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ScheduleQuery>,
) -> ApiResult<Json<Value>> {
    let pool = state.db().await;
    let auth = authenticate_request(&pool, &headers, false, false).await?;
    let branch_id = q.branch_id.unwrap_or_else(|| auth.active_branch_id.clone());
    let date = q.date.unwrap_or_else(today_ist_str);
    let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT a.token_number, p.full_name, c.name, a.status, a.start_time
         FROM appointments a
         JOIN patients p ON p.id = a.patient_id
         JOIN chairs c ON c.id = a.chair_id
         WHERE a.branch_id = ? AND a.appt_date = ? AND a.status IN ('arrived','in_chair','confirmed','scheduled')
         ORDER BY CASE a.status WHEN 'in_chair' THEN 0 WHEN 'arrived' THEN 1 ELSE 2 END, a.start_time ASC",
    )
    .bind(&branch_id)
    .bind(&date)
    .fetch_all(&pool)
    .await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|(tok, name, chair, status, start)| {
            // Privacy-safe initials only (no full name, no phone, no reason, no clinical info!)
            let initials: String = name
                .split_whitespace()
                .filter_map(|w| w.chars().next())
                .map(|c| c.to_ascii_uppercase().to_string())
                .collect::<Vec<_>>()
                .join(".");
            json!({
                "token": tok,
                "initials": format!("{initials}."),
                "chair": chair,
                "status": status,
                "slot": start,
            })
        })
        .collect();

    Ok(Json(json!({ "date": date, "items": items })))
}
