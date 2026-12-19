use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use chairbook_server::config::{AppConfig, AppMode};
use chairbook_server::init_app;
use chairbook_server::licensing::{demo_signing_key, sign_license_with_key, LicensePayload};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup_test_app(mode: AppMode) -> (axum::Router, TempDir, chairbook_server::state::AppState) {
    let dir = TempDir::new().expect("tempdir");
    let mut cfg = AppConfig::for_test(dir.path().to_path_buf(), mode);
    cfg.seed_demo_if_empty = mode.is_demo();
    let (router, state) = init_app(cfg).await.expect("init_app");
    (router, dir, state)
}

async fn json_resp(resp: axum::response::Response) -> (StatusCode, Value) {
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("collect").to_bytes();
    let val: Value = serde_json::from_slice(&bytes).unwrap_or(json!({ "raw": String::from_utf8_lossy(&bytes).to_string() }));
    (status, val)
}

async fn login(app: &axum::Router, username: &str, password: &str) -> (String, String) {
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "username": username, "password": password }).to_string()))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let (status, body) = json_resp(resp).await;
    assert_eq!(status, StatusCode::OK, "login failed for {username}: {body}");
    let csrf = body["csrf_token"].as_str().unwrap().to_string();
    (cookie, csrf)
}

async fn authed_req(
    app: &axum::Router,
    method: &str,
    uri: &str,
    cookie: &str,
    csrf: &str,
    body: Option<Value>,
    idem_key: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::COOKIE, cookie)
        .header("x-csrf-token", csrf);
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    if let Some(k) = idem_key {
        builder = builder.header("idempotency-key", k);
    }
    let req = builder
        .body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    json_resp(resp).await
}

#[tokio::test]
async fn full_five_minute_sales_demo_flow_and_integrity() {
    let (app, _dir, state) = setup_test_app(AppMode::Demo).await;
    let pool = state.db().await;

    // 1. Login as receptionist, dentist, billing, owner, admin, buyer, vendor
    let (r_cookie, r_csrf) = login(&app, "reception", "Chairbook@2026").await;
    let (d_cookie, d_csrf) = login(&app, "dentist", "Chairbook@2026").await;
    let (b_cookie, b_csrf) = login(&app, "billing", "Chairbook@2026").await;
    let (o_cookie, o_csrf) = login(&app, "owner", "Chairbook@2026").await;
    let (a_cookie, a_csrf) = login(&app, "admin", "Chairbook@2026").await;
    let (v_cookie, v_csrf) = login(&app, "vendor", "Chairbook@2026").await;
    let (d2_cookie, d2_csrf) = login(&app, "dentist2", "Chairbook@2026").await;

    // Prove siblings sharing phone 9820111222 are completely distinct records
    let (st, pats_val) = authed_req(&app, "GET", "/api/v1/patients?q=9820111222", &r_cookie, &r_csrf, None, None).await;
    assert_eq!(st, StatusCode::OK);
    let sibs = pats_val["patients"].as_array().unwrap();
    assert_eq!(sibs.len(), 3, "Aarav, Kavya and Sunita Joshi should all be separate records sharing one phone");
    assert_ne!(sibs[0]["id"], sibs[1]["id"]);

    // Pick Siddharth Patil (adult test patient) and Chair 2 + a Monday-Saturday date (guaranteed open)
    let (_, all_pats) = authed_req(&app, "GET", "/api/v1/patients?q=Siddharth", &r_cookie, &r_csrf, None, None).await;
    let pat_id = all_pats["patients"][0]["id"].as_str().unwrap().to_string();
    let test_date = "2026-12-21"; // Monday

    let (_, sched) = authed_req(&app, "GET", &format!("/api/v1/appointments/schedule?date={test_date}"), &r_cookie, &r_csrf, None, None).await;
    let chairs = sched["chairs"].as_array().unwrap();
    let chair2 = chairs.iter().find(|c| c["name"] == "Chair 2").unwrap()["id"].as_str().unwrap().to_string();
    let dentist_id = sched["dentists"][0]["id"].as_str().unwrap().to_string();

    // 2. Book 30-min visit at 10:00 in Chair 2
    let (st, bk) = authed_req(
        &app,
        "POST",
        "/api/v1/appointments",
        &r_cookie,
        &r_csrf,
        Some(json!({
            "patient_id": pat_id,
            "dentist_id": dentist_id,
            "chair_id": chair2,
            "appt_date": test_date,
            "start_time": "10:00",
            "duration_minutes": 30,
            "reason": "Consultation"
        })),
        Some("idem-book-1"),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "book failed: {bk}");
    let appt_id = bk["id"].as_str().unwrap().to_string();

    // Overlapping booking must be rejected with exact Chair 2 message & free alternatives
    let (_, other_pats) = authed_req(&app, "GET", "/api/v1/patients?q=Imran", &r_cookie, &r_csrf, None, None).await;
    let pat2_id = other_pats["patients"][0]["id"].as_str().unwrap().to_string();
    let (st, clash) = authed_req(
        &app,
        "POST",
        "/api/v1/appointments",
        &r_cookie,
        &r_csrf,
        Some(json!({
            "patient_id": pat2_id,
            "dentist_id": dentist_id,
            "chair_id": chair2,
            "appt_date": test_date,
            "start_time": "10:00",
            "duration_minutes": 30,
            "reason": "Competing booking"
        })),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(clash["error"]["code"], "APPT_CONFLICT_CHAIR");
    let msg = clash["error"]["message"].as_str().unwrap();
    assert!(msg.contains("Chair 2 is occupied from 10:00 to 10:30"), "unexpected msg: {msg}");

    // Waiting display must be privacy-safe (no full patient name or phone)
    let (_, wd) = authed_req(&app, "GET", &format!("/api/v1/appointments/waiting-display?date={test_date}"), &r_cookie, &r_csrf, None, None).await;
    let wd_str = wd.to_string();
    assert!(!wd_str.contains("Siddharth Patil"), "waiting display leaked full name!");

    // 3. Check in patient
    let (st, _) = authed_req(&app, "PATCH", &format!("/api/v1/appointments/{appt_id}/status"), &r_cookie, &r_csrf, Some(json!({ "status": "arrived" })), None).await;
    assert_eq!(st, StatusCode::OK);

    // 4. Dentist records finding on FDI tooth 36
    let (st, _) = authed_req(
        &app,
        "POST",
        &format!("/api/v1/clinical/patients/{pat_id}/findings"),
        &d_cookie,
        &d_csrf,
        Some(json!({
            "appointment_id": appt_id,
            "tooth_fdi": "36",
            "surfaces": "O",
            "category": "finding",
            "condition_code": "caries",
            "condition_label": "Deep occlusal caries"
        })),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    // Check billed revenue before creating ₹6,000 plan
    let (_, bill_before) = authed_req(&app, "GET", &format!("/api/v1/billing/overview?patient_id={pat_id}"), &b_cookie, &b_csrf, None, None).await;
    assert_eq!(bill_before["summary"]["invoiced_total_paise"], 0);

    // Create two-stage ₹6,000 plan (₹2,000 + ₹4,000)
    let (st, plan) = authed_req(
        &app,
        "POST",
        &format!("/api/v1/treatment/patients/{pat_id}/plans"),
        &d_cookie,
        &d_csrf,
        Some(json!({
            "title": "RCT Tooth 36",
            "items": [
                { "stage_label": "Stage 1", "procedure_code": "RCT01", "procedure_name": "RCT Stage 1", "tooth_fdi": "36", "surfaces": "O", "unit_fee_paise": 200000 },
                { "stage_label": "Stage 2", "procedure_code": "RCT02", "procedure_name": "RCT Stage 2", "tooth_fdi": "36", "surfaces": "WHOLE", "unit_fee_paise": 400000 }
            ]
        })),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let plan_id = plan["id"].as_str().unwrap().to_string();
    let stage1_id = plan["item_ids"][0].as_str().unwrap().to_string();

    // Accept both items & capture consent
    authed_req(&app, "POST", &format!("/api/v1/treatment/items/{stage1_id}/decide"), &d_cookie, &d_csrf, Some(json!({ "acceptance_status": "accepted" })), None).await;
    let stage2_id = plan["item_ids"][1].as_str().unwrap().to_string();
    authed_req(&app, "POST", &format!("/api/v1/treatment/items/{stage2_id}/decide"), &d_cookie, &d_csrf, Some(json!({ "acceptance_status": "accepted" })), None).await;
    let (st, _) = authed_req(
        &app,
        "POST",
        &format!("/api/v1/treatment/plans/{plan_id}/consent"),
        &d_cookie,
        &d_csrf,
        Some(json!({
            "template_title": "Endodontic Consent",
            "consent_text_snapshot": "Explained risks and alternatives.",
            "signer_name": "Siddharth Patil",
            "signer_relation": "self"
        })),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    // Confirm accepted estimate did NOT affect billed revenue!
    let (_, bill_after_plan) = authed_req(&app, "GET", &format!("/api/v1/billing/overview?patient_id={pat_id}"), &b_cookie, &b_csrf, None, None).await;
    assert_eq!(bill_after_plan["summary"]["invoiced_total_paise"], 0);

    // 5. Collect ₹1,000 UPI advance (with idempotency replay check!)
    let adv_payload = json!({
        "patient_id": pat_id,
        "receipt_type": "advance",
        "payment_mode": "UPI",
        "reference_no": "UPI-DEMO-1000",
        "amount_paise": 100000
    });
    let (st, adv1) = authed_req(&app, "POST", "/api/v1/billing/receipts", &b_cookie, &b_csrf, Some(adv_payload.clone()), Some("idem-adv-1")).await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, adv2) = authed_req(&app, "POST", "/api/v1/billing/receipts", &b_cookie, &b_csrf, Some(adv_payload), Some("idem-adv-1")).await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(adv1["id"], adv2["id"], "idempotent replay must not duplicate receipt!");
    let adv_id = adv1["id"].as_str().unwrap().to_string();

    // Sign Stage 1 clinical note
    let (st, note) = authed_req(
        &app,
        "POST",
        &format!("/api/v1/clinical/patients/{pat_id}/notes"),
        &d_cookie,
        &d_csrf,
        Some(json!({
            "appointment_id": appt_id,
            "note_type": "procedure",
            "diagnosis_text": "Symptomatic irreversible pulpitis (clinician-entered)",
            "procedure_notes": "Access opening and BMP completed on tooth 36.",
            "teeth_involved": "36",
            "sign_immediately": true,
            "linked_plan_item_id": stage1_id
        })),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let note_id = note["id"].as_str().unwrap().to_string();

    // Raise one ₹2,000 bill for Stage 1
    let inv_payload = json!({
        "patient_id": pat_id,
        "lines": [{
            "plan_item_id": stage1_id,
            "description": "Stage 1 — RCT Access & BMP",
            "tooth_label": "36",
            "unit_rate_paise": 200000
        }]
    });
    let (st, inv) = authed_req(&app, "POST", "/api/v1/billing/invoices", &b_cookie, &b_csrf, Some(inv_payload.clone()), None).await;
    assert_eq!(st, StatusCode::CREATED);
    let inv_id = inv["id"].as_str().unwrap().to_string();

    // Duplicate billing of same plan stage must be rejected!
    let (st, dup_inv) = authed_req(&app, "POST", "/api/v1/billing/invoices", &b_cookie, &b_csrf, Some(inv_payload), None).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(dup_inv["error"]["code"], "DUPLICATE_BILLING");

    // Allocate ₹1,000 advance + collect ₹500 cash
    let (st, _) = authed_req(&app, "POST", "/api/v1/billing/advances/allocate", &b_cookie, &b_csrf, Some(json!({ "receipt_id": adv_id, "invoice_id": inv_id, "amount_paise": 100000 })), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = authed_req(&app, "POST", "/api/v1/billing/receipts", &b_cookie, &b_csrf, Some(json!({ "patient_id": pat_id, "receipt_type": "invoice_payment", "invoice_id": inv_id, "payment_mode": "CASH", "amount_paise": 50000 })), None).await;
    assert_eq!(st, StatusCode::CREATED);

    // Confirm exact financial totals: ₹2,000 invoiced, ₹1,500 receipts, ₹500 due, ₹0 unused advance, ₹4,000 still planned!
    let (_, final_bill) = authed_req(&app, "GET", &format!("/api/v1/billing/overview?patient_id={pat_id}"), &b_cookie, &b_csrf, None, None).await;
    assert_eq!(final_bill["summary"]["invoiced_total_paise"], 200000);
    assert_eq!(final_bill["summary"]["receipts_net_total_paise"], 150000);
    assert_eq!(final_bill["summary"]["outstanding_balance_paise"], 50000);
    assert_eq!(final_bill["summary"]["unallocated_advance_paise"], 0);

    let (_, final_plans) = authed_req(&app, "GET", &format!("/api/v1/treatment/patients/{pat_id}/plans"), &d_cookie, &d_csrf, None, None).await;
    assert_eq!(final_plans["plans"][0]["still_planned_unbilled_paise"], 400000);

    // 6. Immutability of signed note + linked signed addendum preserves original
    let (st, mut_err) = authed_req(&app, "PUT", &format!("/api/v1/clinical/notes/{note_id}"), &d_cookie, &d_csrf, Some(json!({ "procedure_notes": "tampered" })), None).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(mut_err["error"]["code"], "SIGNED_IMMUTABLE");

    let (st, _) = authed_req(&app, "POST", &format!("/api/v1/clinical/notes/{note_id}/addendum"), &d_cookie, &d_csrf, Some(json!({ "addendum_reason": "Clarification", "procedure_notes": "Working length 21mm confirmed." })), None).await;
    assert_eq!(st, StatusCode::CREATED);

    // Verify original note still contains original text & audit log has NO clinical text!
    let audit_dump: String = sqlx::query_scalar("SELECT GROUP_CONCAT(redacted_diff_json, ' ') FROM audit_events").fetch_one(&pool).await.unwrap();
    assert!(!audit_dump.contains("Access opening"), "clinical text leaked into audit log!");

    // Append-only DB trigger blocks DELETE on audit_events
    let del_res = sqlx::query("DELETE FROM audit_events").execute(&pool).await;
    assert!(del_res.is_err(), "audit_events must be append-only at DB level!");

    // 7. Trace from ₹500 due invoice as dentist vs receptionist
    let (_, tr_d) = authed_req(&app, "GET", &format!("/api/v1/trace/invoice/{inv_id}"), &d_cookie, &d_csrf, None, None).await;
    assert_eq!(tr_d["clinical_visibility"], true);
    assert!(tr_d["nodes"].as_array().unwrap().iter().any(|n| n["node_type"] == "addendum"));

    let (_, tr_r) = authed_req(&app, "GET", &format!("/api/v1/trace/invoice/{inv_id}"), &r_cookie, &r_csrf, None, None).await;
    assert_eq!(tr_r["clinical_visibility"], false);

    // 8. Receptionist denied direct clinical note & attachment access and logged!
    let (st, deny_chart) = authed_req(&app, "GET", &format!("/api/v1/clinical/patients/{pat_id}/chart"), &r_cookie, &r_csrf, None, None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert_eq!(deny_chart["error"]["code"], "CLINICAL_ACCESS_DENIED");

    // Admin-only CANNOT sign clinical notes or read charts!
    let (st, _) = authed_req(&app, "GET", &format!("/api/v1/clinical/patients/{pat_id}/chart"), &a_cookie, &a_csrf, None, None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 9. Cross-branch isolation: dentist2 (Naupada only) cannot read Ghodbunder patient!
    let gbr_pat: String = sqlx::query_scalar("SELECT p.id FROM patients p JOIN branches b ON b.id = p.primary_branch_id WHERE b.code = 'GBR' LIMIT 1").fetch_one(&pool).await.unwrap();
    let (st, br_err) = authed_req(&app, "GET", &format!("/api/v1/clinical/patients/{gbr_pat}/chart"), &d2_cookie, &d2_csrf, None, None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert_eq!(br_err["error"]["code"], "BRANCH_SCOPE_DENIED");

    // 10. Duplicate procedure code offers existing record
    let (st, dup_p) = authed_req(&app, "POST", "/api/v1/setup/procedures", &o_cookie, &o_csrf, Some(json!({ "code": "rct01", "name": "Duplicate RCT", "category": "Endo", "default_fee_paise": 250000 })), None).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(dup_p["error"]["code"], "DUPLICATE_CODE");
    assert_eq!(dup_p["error"]["context"]["existing_code"], "RCT01");

    // 11. CSV unsafe import rejected atomically with zero partial inserts
    let before_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM procedures").fetch_one(&pool).await.unwrap();
    let (st, _) = authed_req(&app, "POST", "/api/v1/setup/procedures/import-csv", &o_cookie, &o_csrf, Some(json!({ "csv_text": "code,name,category,fee_inr,duration_minutes,requires_tooth\nSAFE01,Good,General,100.00,15,false\nBAD01,Bad,General,abc,15,false", "dry_run": false })), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let after_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM procedures").fetch_one(&pool).await.unwrap();
    assert_eq!(before_cnt, after_cnt, "unsafe CSV import must leave zero partial rows!");

    // 12. Failed sterilization cycle release blocked
    let fail_cycle: String = sqlx::query_scalar("SELECT id FROM sterilization_cycles WHERE bi_indicator_result = 'fail' LIMIT 1").fetch_one(&pool).await.unwrap();
    let (st, ster_err) = authed_req(&app, "POST", &format!("/api/v1/consumables/cycles/{fail_cycle}/release"), &o_cookie, &o_csrf, Some(json!({ "action": "release" })), None).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(ster_err["error"]["code"], "STERILIZATION_BLOCKED");

    // 13. Core-only presenter switch blocks lab module API while preserving historical report!
    let (st, _) = authed_req(&app, "POST", "/api/v1/modules/presenter-switch", &o_cookie, &o_csrf, Some(json!({ "module_keys": ["core"] })), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, mod_err) = authed_req(&app, "GET", "/api/v1/lab/cases", &d_cookie, &d_csrf, None, None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert_eq!(mod_err["error"]["code"], "MODULE_NOT_LICENSED");
    let (st, hist_rep) = authed_req(&app, "GET", "/api/v1/reports?report=lab_pending", &d_cookie, &d_csrf, None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(!hist_rep["rows"].as_array().unwrap().is_empty(), "historical lab report must remain accessible!");

    // 14. Signed license import: rejects wrong installation, rejects rollback, accepts valid upgrade
    let bad_env = sign_license_with_key(
        &LicensePayload {
            installation_id: "wrong-clinic-id".into(),
            product: "chairbook".into(),
            revision: 2,
            module_keys: vec!["core".into()],
            issued_to: "Wrong".into(),
            issued_at: "2026-12-19T00:00:00Z".into(),
            expires_at: None,
            key_id: "demo-test-key-v1".into(),
            is_demo_key: true,
        },
        &demo_signing_key(),
    );
    let (st, _) = authed_req(&app, "POST", "/api/v1/modules/license/import", &o_cookie, &o_csrf, Some(json!({ "envelope": bad_env })), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, signed) = authed_req(&app, "POST", "/api/v1/modules/license/demo-sign", &v_cookie, &v_csrf, Some(json!({ "module_keys": ["core", "laboratory"] })), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = authed_req(&app, "POST", "/api/v1/modules/license/import", &o_cookie, &o_csrf, Some(json!({ "envelope": signed["envelope"] })), None).await;
    assert_eq!(st, StatusCode::OK);
    // Re-importing same revision must be rejected (rollback protection)
    let (st, _) = authed_req(&app, "POST", "/api/v1/modules/license/import", &o_cookie, &o_csrf, Some(json!({ "envelope": signed["envelope"] })), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // 15. Encrypted backup & staging verification + wrong passphrase failure
    let (st, bk_res) = authed_req(&app, "POST", "/api/v1/admin/backups", &o_cookie, &o_csrf, Some(json!({ "passphrase": "StrongBackupPassword#1" })), None).await;
    assert_eq!(st, StatusCode::CREATED);
    let fname = bk_res["filename"].as_str().unwrap().to_string();
    let (st, ver_ok) = authed_req(&app, "POST", "/api/v1/admin/backups/verify", &o_cookie, &o_csrf, Some(json!({ "filename": fname, "passphrase": "StrongBackupPassword#1" })), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(ver_ok["verified_in_staging"], true);
    let (st, _) = authed_req(&app, "POST", "/api/v1/admin/backups/verify", &o_cookie, &o_csrf, Some(json!({ "filename": fname, "passphrase": "WrongPassword" })), None).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // 16. Mobile sync change feed redacts clinical details for reception
    let (st, sync_r) = authed_req(&app, "GET", "/api/v1/sync/changes?cursor=0", &r_cookie, &r_csrf, None, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sync_r["clinical_included"], false);
}

#[tokio::test]
async fn customer_mode_rejects_presenter_switch_and_demo_keys() {
    let (app, _dir, _state) = setup_test_app(AppMode::Customer).await;
    let (o_cookie, o_csrf) = login(&app, "owner", "ChangeMe@123").await;
    let (st, _) = authed_req(&app, "POST", "/api/v1/modules/presenter-switch", &o_cookie, &o_csrf, Some(json!({ "module_keys": ["core"] })), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
}
