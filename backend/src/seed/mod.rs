//! Repeatable fictional seed for **Thane Smiles Dental Care** (demo mode only).
//! Includes 2 branches (Naupada Main + Ghodbunder Road), 2+2 chairs, 3 practitioners,
//! 40 synthetic Indian patients, siblings sharing a phone, 6 weeks of linked visits,
//! plans, consents, signed notes, lab jobs, invoices, receipts, perio, ortho,
//! consumables, sterilization cycles (incl. a failed blocked cycle), recalls, enquiries, CRs.

use crate::auth::{hash_password, sha256_hex};
use crate::domain::dates::{now_utc_rfc3339, today_ist};
use crate::licensing::{all_module_keys, demo_signing_key, sign_license_with_key, LicensePayload};
use chrono::Duration;
use sqlx::SqlitePool;
use std::fs;
use std::path::Path;
use uuid::Uuid;

fn det_id(label: &str) -> String {
    let h = sha256_hex(&format!("chairbook-seed-v1::{label}"));
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

pub async fn is_seeded(pool: &SqlitePool) -> bool {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM installation_meta")
        .fetch_one(pool)
        .await
        .unwrap_or(0);
    count > 0
}

pub async fn seed_blank_customer(pool: &SqlitePool, clinic_name: &str) -> Result<(), sqlx::Error> {
    if is_seeded(pool).await {
        return Ok(());
    }
    let now = now_utc_rfc3339();
    let inst_id = Uuid::new_v4().to_string();
    let b1 = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO installation_meta (id, installation_id, product, mode, clinic_name, legal_name, tagline, logo_text,
         phone, email, stationery_header, stationery_footer, privacy_notice, default_slot_minutes, idle_lock_minutes, created_at, updated_at)
         VALUES (1, ?, 'chairbook', 'customer', ?, ?, '', 'CB', '', '', ?, 'Subject to local jurisdiction.', 'Clinic privacy notice placeholder — review before go-live.', 30, 15, ?, ?)",
    )
    .bind(&inst_id)
    .bind(clinic_name)
    .bind(clinic_name)
    .bind(clinic_name)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    sqlx::query(
        "INSERT INTO branches (id, code, name, address_line1, city, state, state_code, pin_code, is_primary, active, created_at, updated_at)
         VALUES (?, 'MAIN', 'Main Clinic', 'Configure address in Setup', 'Thane', 'Maharashtra', '27', '400602', 1, 1, ?, ?)",
    )
    .bind(&b1)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    let owner_hash = hash_password("ChangeMe@123").expect("hash");
    let uid = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO users (id, username, full_name, password_hash, role, can_sign_clinical, default_branch_id, all_branches_access, is_practitioner, created_at, updated_at)
         VALUES (?, 'owner', 'Clinic Owner', ?, 'clinic_owner', 0, ?, 1, 0, ?, ?)",
    )
    .bind(&uid)
    .bind(&owner_hash)
    .bind(&b1)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn seed_demo_data(pool: &SqlitePool, attachments_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if is_seeded(pool).await {
        return Ok(());
    }
    fs::create_dir_all(attachments_dir)?;
    let now = now_utc_rfc3339();
    let today = today_ist();
    let today_s = today.format("%Y-%m-%d").to_string();
    let fy = crate::domain::dates::financial_year_for_date(today);

    let inst_id = "cb-demo-thane-smiles-0001";
    sqlx::query(
        "INSERT INTO installation_meta (id, installation_id, product, mode, clinic_name, legal_name, tagline, logo_text,
         phone, email, website, gstin, pan, default_currency, timezone, fy_start_month,
         stationery_header, stationery_footer, privacy_notice, default_slot_minutes, idle_lock_minutes, created_at, updated_at)
         VALUES (1, ?, 'chairbook', 'demo', 'Thane Smiles Dental Care', 'Thane Smiles Dental Care LLP (Fictional Demo)',
         'Preventive, Restorative & Family Dentistry', 'TS',
         '+91 22 2540 0199', 'desk@thanesmiles-demo.example', 'https://thanesmiles-demo.example',
         '27AADCT0000A1Z5', 'AADCT0000A', 'INR', 'Asia/Kolkata', 4,
         'Thane Smiles Dental Care · Naupada & Ghodbunder Road, Thane (Fictional Demo Data)',
         'Fictional sales demonstration stationery · Verify statutory, GST, and DCI rules before live clinical use.',
         'Demo Privacy Notice: All records shown are fictional synthetic examples. Contact privacy@thanesmiles-demo.example for access/correction/withdrawal requests.',
         30, 15, ?, ?)",
    )
    .bind(inst_id)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    // Branches
    let b_main = det_id("branch-naupada");
    let b_ghod = det_id("branch-ghodbunder");
    sqlx::query(
        "INSERT INTO branches (id, code, name, address_line1, address_line2, city, state, state_code, pin_code, phone, email, gstin, is_primary, active, created_at, updated_at)
         VALUES (?, 'NAU', 'Naupada Main Clinic', '204, Gokhale Road Commercial Arcade', 'Near Gaondevi Mandir, Naupada', 'Thane', 'Maharashtra', '27', '400602', '+91 22 2540 0199', 'naupada@thanesmiles-demo.example', '27AADCT0000A1Z5', 1, 1, ?, ?)",
    )
    .bind(&b_main)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO branches (id, code, name, address_line1, address_line2, city, state, state_code, pin_code, phone, email, gstin, is_primary, active, created_at, updated_at)
         VALUES (?, 'GBR', 'Ghodbunder Road Branch', '108, Hiranandani Meadows Arcade', 'Ghodbunder Road', 'Thane', 'Maharashtra', '27', '400610', '+91 22 2589 0299', 'gbr@thanesmiles-demo.example', '27AADCT0000A1Z5', 0, 1, ?, ?)",
    )
    .bind(&b_ghod)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    // Chairs (2 in Main, 2 in Ghodbunder)
    let c1 = det_id("chair-1");
    let c2 = det_id("chair-2");
    let c3 = det_id("chair-3");
    let c4 = det_id("chair-4");
    for (id, bid, code, name, desc, ord) in [
        (&c1, &b_main, "CH1", "Chair 1", "Primary operatory with RVG sensor", 1),
        (&c2, &b_main, "CH2", "Chair 2", "Endodontic & restorative chair", 2),
        (&c3, &b_ghod, "GCH1", "GBR Chair 1", "General & hygiene operatory", 1),
        (&c4, &b_ghod, "GCH2", "GBR Chair 2", "Ortho & consult chair", 2),
    ] {
        sqlx::query(
            "INSERT INTO chairs (id, branch_id, code, name, description, display_order, active, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, 1, ?, ?)",
        )
        .bind(id)
        .bind(bid)
        .bind(code)
        .bind(name)
        .bind(desc)
        .bind(ord)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Clinic hours (Mon-Sat 09:00–20:00, break 13:30–14:30; Sun closed)
    for bid in [&b_main, &b_ghod] {
        for dow in 0..7i64 {
            let is_open = if dow == 6 { 0 } else { 1 };
            sqlx::query(
                "INSERT INTO clinic_hours (id, branch_id, day_of_week, is_open, open_time, close_time, break_start, break_end)
                 VALUES (?, ?, ?, ?, '09:00', '20:00', '13:30', '14:30')",
            )
            .bind(det_id(&format!("hours-{bid}-{dow}")))
            .bind(bid)
            .bind(dow)
            .bind(is_open)
            .execute(pool)
            .await?;
        }
    }

    // Demo signed license manifest (all modules enabled by default in demo)
    let modules = all_module_keys();
    let payload = LicensePayload {
        installation_id: inst_id.to_string(),
        product: "chairbook".to_string(),
        revision: 1,
        module_keys: modules.clone(),
        issued_to: "Thane Smiles Dental Care (Sales Demo)".to_string(),
        issued_at: now.clone(),
        expires_at: None,
        key_id: "demo-test-key-v1".to_string(),
        is_demo_key: true,
    };
    let env = sign_license_with_key(&payload, &demo_signing_key());
    sqlx::query(
        "INSERT INTO license_manifests (id, installation_id, product, revision, module_keys_json, issued_to, issued_at, expires_at, key_id, is_demo_key, raw_manifest_json, signature_b64, imported_at, active)
         VALUES (?, ?, 'chairbook', 1, ?, ?, ?, NULL, 'demo-test-key-v1', 1, ?, ?, ?, 1)",
    )
    .bind(det_id("lic-rev-1"))
    .bind(inst_id)
    .bind(serde_json::to_string(&modules)?)
    .bind(&payload.issued_to)
    .bind(&now)
    .bind(serde_json::to_string(&env)?)
    .bind(&env.signature_b64)
    .bind(&now)
    .execute(pool)
    .await?;

    // Users (password for all demo role accounts: Chairbook@2026)
    let pw = hash_password("Chairbook@2026").expect("argon2 hash");
    let u_owner = det_id("user-owner");
    let u_meera = det_id("user-meera");
    let u_rohan = det_id("user-rohan");
    let u_ananya = det_id("user-ananya");
    let u_asst = det_id("user-asst");
    let u_recep = det_id("user-recep");
    let u_bill = det_id("user-bill");
    let u_audit = det_id("user-audit");
    let u_admin = det_id("user-admin");
    let u_buyer = det_id("user-buyer");
    let u_vendor = det_id("user-vendor");

    let users_seed: Vec<(&str, &str, &str, &str, i64, i64, &str, &str, &str, &str, &str, i64)> = vec![
        (&u_owner, "owner", "Dr. Meera Deshmukh (Owner)", "clinic_owner", 1, 1, "MSDC-DEMO-10421", "Maharashtra State Dental Council", "Endodontics", "BDS, MDS", &b_main, 1),
        (&u_meera, "dentist", "Dr. Meera Deshmukh", "dentist", 1, 1, "MSDC-DEMO-10421", "Maharashtra State Dental Council", "Endodontics", "BDS, MDS", &b_main, 1),
        (&u_rohan, "dentist2", "Dr. Rohan Kulkarni", "dentist", 1, 1, "MSDC-DEMO-14890", "Maharashtra State Dental Council", "Prosthodontics", "BDS", &b_main, 0),
        (&u_ananya, "dentist3", "Dr. Ananya Nair", "dentist", 1, 1, "MSDC-DEMO-16203", "Maharashtra State Dental Council", "Orthodontics", "BDS, MDS", &b_ghod, 1),
        (&u_asst, "assistant", "Sneha Sawant", "assistant", 0, 0, "", "", "Chairside Assistant", "Cert. DA", &b_main, 0),
        (&u_recep, "reception", "Priya Jadhav", "receptionist", 0, 0, "", "", "Front Desk", "", &b_main, 0),
        (&u_bill, "billing", "Nitin Bhosale", "billing", 0, 0, "", "", "Billing Desk", "", &b_main, 1),
        (&u_audit, "auditor", "Suresh Iyer", "auditor", 0, 0, "", "", "Audit Reviewer", "CA", &b_main, 1),
        (&u_admin, "admin", "Kiran More (Admin Only)", "admin_only", 0, 0, "", "", "System Admin", "", &b_main, 1),
        (&u_buyer, "buyer", "Meera Deshmukh (Buyer)", "buyer", 0, 0, "", "", "Clinic Buyer", "", &b_main, 1),
        (&u_vendor, "vendor", "Chairbook Vendor Desk (Demo)", "vendor", 0, 0, "", "", "License Provisioning", "", &b_main, 1),
    ];

    for (id, uname, fname, role, sign, prac, reg, council, spec, qual, def_b, all_b) in users_seed {
        sqlx::query(
            "INSERT INTO users (id, username, full_name, email, phone, password_hash, role, can_sign_clinical,
             registration_number, registration_council, speciality, qualification, default_branch_id, all_branches_access,
             is_practitioner, active, created_at, updated_at)
             VALUES (?, ?, ?, ?, '', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?)",
        )
        .bind(id)
        .bind(uname)
        .bind(fname)
        .bind(format!("{uname}@thanesmiles-demo.example"))
        .bind(&pw)
        .bind(role)
        .bind(sign)
        .bind(reg)
        .bind(council)
        .bind(spec)
        .bind(qual)
        .bind(def_b)
        .bind(all_b)
        .bind(prac)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;

        sqlx::query("INSERT OR IGNORE INTO user_branches (user_id, branch_id) VALUES (?, ?)")
            .bind(id)
            .bind(def_b)
            .execute(pool)
            .await?;
    }

    // Dr. Rohan works only Naupada (tests cross-branch isolation!); Reception works only Naupada.

    // Payment modes
    for (code, label, req_ref) in [
        ("CASH", "Cash", 0),
        ("UPI", "UPI", 1),
        ("CARD", "Debit / Credit Card", 1),
        ("BANK_TRANSFER", "NEFT / IMPS", 1),
    ] {
        sqlx::query("INSERT INTO payment_modes (id, code, label, requires_reference, active) VALUES (?, ?, ?, ?, 1)")
            .bind(det_id(&format!("pm-{code}")))
            .bind(code)
            .bind(label)
            .bind(req_ref)
            .execute(pool)
            .await?;
    }

    // Tax profiles (clearly labelled illustrative demo profiles!)
    let tp_exempt = det_id("tax-exempt-health");
    let tp_gst12 = det_id("tax-gst12-goods");
    let tp_gst18 = det_id("tax-gst18-cosmetic");
    let tp_review = det_id("tax-review");
    for (id, code, name, stype, hsn, treat, cgst, sgst, igst, incl, notes) in [
        (&tp_exempt, "HEALTH_EXEMPT", "Healthcare Service — Exempt (Illustrative Demo)", "service", "999312", "exempt", 0, 0, 0, 0, "Illustrative demo profile only. Confirm SAC & exemption applicability with CA."),
        (&tp_gst12, "GOODS_GST12", "Oral Care Goods — 12% GST (Illustrative Demo)", "goods", "3306", "taxable", 600, 600, 1200, 1, "Illustrative tax-inclusive demo profile."),
        (&tp_gst18, "COSMETIC_GST18", "Elective Cosmetic Service — 18% GST (Illustrative Demo)", "service", "999722", "taxable", 900, 900, 1800, 0, "Illustrative tax-exclusive demo profile."),
        (&tp_review, "NEEDS_REVIEW", "Unconfirmed Tax Setup — Review Required", "service", "", "review_required", 0, 0, 0, 0, "Blocks issuance until qualified reviewer sets applicable treatment."),
    ] {
        sqlx::query(
            "INSERT INTO tax_profiles (id, code, name, supply_type, hsn_sac, tax_treatment, cgst_bps, sgst_bps, igst_bps, price_includes_tax, effective_from, is_demo_illustrative, notes, active, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '2026-04-01', 1, ?, 1, ?, ?)",
        )
        .bind(id)
        .bind(code)
        .bind(name)
        .bind(stype)
        .bind(hsn)
        .bind(treat)
        .bind(cgst)
        .bind(sgst)
        .bind(igst)
        .bind(incl)
        .bind(notes)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Procedures (codes normalized uppercase)
    let procs = [
        ("CONS01", "Consultation & Oral Examination", "Consultation", 500_00, 20, 0, &tp_exempt),
        ("XRAY01", "Intraoral Periapical Radiograph (RVG)", "Diagnostics", 300_00, 15, 1, &tp_exempt),
        ("SCAL01", "Ultrasonic Scaling & Polishing", "Preventive", 1_500_00, 40, 0, &tp_exempt),
        ("COMP01", "Composite Restoration (Single Surface)", "Restorative", 1_800_00, 30, 1, &tp_exempt),
        ("RCT01", "Root Canal Treatment — Stage 1 (Access & BMP)", "Endodontics", 2_000_00, 45, 1, &tp_exempt),
        ("RCT02", "Root Canal Treatment — Stage 2 (Obturation)", "Endodontics", 4_000_00, 45, 1, &tp_exempt),
        ("CRWN01", "Zirconia Crown (Lab Prosthesis)", "Prosthodontics", 9_500_00, 40, 1, &tp_exempt),
        ("EXTR01", "Simple Tooth Extraction", "Oral Surgery", 1_200_00, 30, 1, &tp_exempt),
        ("ORTH01", "Clear Aligner Treatment (Per Stage)", "Orthodontics", 6_500_00, 30, 0, &tp_exempt),
        ("BLCH01", "In-Office Whitening (Elective Cosmetic)", "Cosmetic", 8_000_00, 60, 0, &tp_gst18),
        ("BRSH01", "Interdental Brush Kit (Retail)", "Pharmacy", 450_00, 5, 0, &tp_gst12),
        ("REVW01", "Post-Op Review / Suture Removal", "Follow-up", 0, 15, 0, &tp_exempt),
    ];
    let mut proc_ids = std::collections::HashMap::new();
    for (code, name, cat, fee, dur, req_t, tpid) in procs {
        let id = det_id(&format!("proc-{code}"));
        proc_ids.insert(code.to_string(), id.clone());
        sqlx::query(
            "INSERT INTO procedures (id, code, name, category, default_fee_paise, default_duration_minutes, requires_tooth, allow_multi_tooth, tax_profile_id, billable_by_default, active, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, 1, ?, 1, 1, ?, ?)",
        )
        .bind(&id)
        .bind(code)
        .bind(name)
        .bind(cat)
        .bind(fee)
        .bind(dur)
        .bind(req_t)
        .bind(tpid)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;

        // Branch-specific fee override on Ghodbunder (+₹100 on scaling/consult)
        if code == "CONS01" || code == "SCAL01" {
            sqlx::query(
                "INSERT INTO branch_procedure_fees (branch_id, procedure_id, fee_paise, updated_at)
                 VALUES (?, ?, ?, ?)",
            )
            .bind(&b_ghod)
            .bind(&id)
            .bind(fee + 100_00)
            .bind(&now)
            .execute(pool)
            .await?;
        }
    }

    // Laboratories
    let lab_apex = det_id("lab-apex");
    let lab_sahyadri = det_id("lab-sahyadri");
    for (id, code, name, person, phone, days) in [
        (&lab_apex, "APEX", "Apex Dental Craft Lab (Thane)", "Rajesh Pawar", "+91 98200 44101", 5),
        (&lab_sahyadri, "SAHY", "Sahyadri Ceramic Studio (Mulund)", "Amit Deshpande", "+91 98200 44102", 6),
    ] {
        sqlx::query(
            "INSERT INTO laboratories (id, code, name, contact_person, phone, email, address, turnaround_days, active, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, 'lab@example.test', 'Thane West', ?, 1, ?, ?)",
        )
        .bind(id)
        .bind(code)
        .bind(name)
        .bind(person)
        .bind(phone)
        .bind(days)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Referral sources
    let ref_wom = det_id("ref-wom");
    let ref_walk = det_id("ref-walk");
    let ref_doc = det_id("ref-doc");
    let ref_web = det_id("ref-web");
    for (id, code, name, kind) in [
        (&ref_wom, "WOM", "Family / Word of Mouth", "word_of_mouth"),
        (&ref_walk, "WALK", "Walk-in Signage", "walk_in"),
        (&ref_doc, "DOC", "Referring Physician", "doctor_referral"),
        (&ref_web, "MAPS", "Search / Directory", "online"),
    ] {
        sqlx::query("INSERT INTO referral_sources (id, code, name, kind, active, created_at) VALUES (?, ?, ?, ?, 1, ?)")
            .bind(id)
            .bind(code)
            .bind(name)
            .bind(kind)
            .bind(&now)
            .execute(pool)
            .await?;
    }

    // Consent templates
    let ct_general = det_id("ct-general");
    let ct_rct = det_id("ct-rct");
    let ct_ortho = det_id("ct-ortho");
    for (id, code, title, cat, ver, body) in [
        (&ct_general, "CONS_GEN", "General Dental Examination & Procedure Consent", "general", "v1.0",
         "I confirm that the proposed dental procedure, alternatives, expected fees, and common risks were explained in plain language. I consent to proceed with the accepted plan version."),
        (&ct_rct, "CONS_RCT", "Endodontic (Root Canal) Treatment Informed Consent", "Endodontics", "v1.2",
         "I understand root canal therapy aims to retain the tooth, may require multiple visits and a full-coverage restoration afterward, and carries known risks including post-operative tenderness, instrument separation, or persistent infection requiring retreatment or referral."),
        (&ct_ortho, "CONS_ORTH", "Orthodontic / Aligner Treatment Consent", "Orthodontics", "v1.0",
         "I understand orthodontic movement requires regular reviews, good oral hygiene, and post-treatment retention. Treatment duration is an estimate and depends on biological response and wear compliance."),
    ] {
        sqlx::query(
            "INSERT INTO consent_templates (id, code, title, procedure_category, version_label, body_text, requires_guardian_under_age, active, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, 18, 1, ?, ?)",
        )
        .bind(id)
        .bind(code)
        .bind(title)
        .bind(cat)
        .bind(ver)
        .bind(body)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // 40 synthetic Indian patients (including siblings sharing a phone!)
    let patient_specs: Vec<(&str, &str, &str, &str, &str, &str, &str, &str)> = vec![
        ("Siddharth Patil", "1991-06-14", "male", "9820100101", "Panchpakhadi, Thane", "en", "", "main"),
        ("Aarav Joshi", "2015-03-22", "male", "9820111222", "Naupada, Thane", "mr", "Sunita Joshi", "main"),
        ("Kavya Joshi", "2018-09-10", "female", "9820111222", "Naupada, Thane", "mr", "Sunita Joshi", "main"),
        ("Sunita Joshi", "1986-01-19", "female", "9820111222", "Naupada, Thane", "mr", "", "main"),
        ("Rajendra Gokhale", "1964-11-05", "male", "9820100105", "Ram Maruti Road, Thane", "mr", "", "main"),
        ("Snehal Kulkarni", "1993-04-12", "female", "9820100106", "Vasant Vihar, Thane", "en", "", "main"),
        ("Vikramaditya Rao", "1982-08-29", "male", "9820100107", "Hiranandani Meadows, Thane", "en", "", "ghod"),
        ("Pooja Sawant", "1996-12-03", "female", "9820100108", "Kopri, Thane", "mr", "", "main"),
        ("Imran Shaikh", "1988-02-17", "male", "9820100109", "Majiwada, Thane", "hi", "", "main"),
        ("Neha Deshpande", "1990-07-24", "female", "9820100110", "Waghbil, Thane", "mr", "", "ghod"),
        ("Deepak Sharma", "1979-10-08", "male", "9820100111", "Teen Hath Naka, Thane", "hi", "", "main"),
        ("Ankita Verma", "1995-05-15", "female", "9820100112", "Kolshet Road, Thane", "hi", "", "ghod"),
        ("Prakash Chavan", "1958-03-01", "male", "9820100113", "Kalwa, Thane", "mr", "", "main"),
        ("Ritu Malhotra", "1984-09-27", "female", "9820100114", "Manpada, Thane", "en", "", "ghod"),
        ("Harshad Tendulkar", "1975-06-30", "male", "9820100115", "Charai, Thane", "mr", "", "main"),
        ("Farah Khan", "1992-01-11", "female", "9820100116", "Kausa, Thane", "hi", "", "main"),
        ("Gaurav Mehta", "1989-11-23", "male", "9820100117", "Brahmand, Thane", "en", "", "ghod"),
        ("Shraddha Naik", "1998-04-06", "female", "9820100118", "Kharkar Ali, Thane", "mr", "", "main"),
        ("Manoj Tiwari", "1972-12-18", "male", "9820100119", "Kasarvadavali, Thane", "hi", "", "ghod"),
        ("Lakshmi Sundaram", "1968-02-25", "female", "9820100120", "Pokhran Road 2, Thane", "en", "", "main"),
        ("Omkar Pawar", "2001-08-14", "male", "9820100121", "Louiswadi, Thane", "mr", "", "main"),
        ("Divya Menon", "1994-03-19", "female", "9820100122", "Hiranandani Estate, Thane", "en", "", "ghod"),
        ("Sanjay Agarwal", "1970-05-07", "male", "9820100123", "Patlipada, Thane", "hi", "", "ghod"),
        ("Tejaswini More", "1999-10-12", "female", "9820100124", "Uthalsar, Thane", "mr", "", "main"),
        ("Rohan Banerjee", "1987-07-04", "male", "9820100125", "Balkum, Thane", "en", "", "main"),
        ("Komal Jain", "1997-01-28", "female", "9820100126", "Vartak Nagar, Thane", "hi", "", "main"),
        ("Ashok Salvi", "1961-09-09", "male", "9820100127", "Naupada, Thane", "mr", "", "main"),
        ("Priyanka Bhat", "1991-11-16", "female", "9820100128", "Samata Nagar, Thane", "en", "", "main"),
        ("Nikhil Gupta", "1985-06-02", "male", "9820100129", "Owale, Thane", "hi", "", "ghod"),
        ("Vaishali Bhave", "1976-04-21", "female", "9820100130", "Talaopali, Thane", "mr", "", "main"),
        ("Karan Singh", "1990-12-27", "male", "9820100131", "Mumbra Bypass, Thane", "hi", "", "main"),
        ("Meenakshi Iyer", "1969-08-03", "female", "9820100132", "Anand Nagar, Thane", "en", "", "ghod"),
        ("Sagar Kamble", "2000-02-14", "male", "9820100133", "Wagle Estate, Thane", "mr", "", "main"),
        ("Swati Phadke", "1983-10-30", "female", "9820100134", "Panchpakhadi, Thane", "mr", "", "main"),
        ("Arjun Shetty", "1995-07-08", "male", "9820100135", "Kolshet, Thane", "en", "", "ghod"),
        ("Bhavna Parekh", "1978-05-19", "female", "9820100136", "Gokhale Road, Thane", "en", "", "main"),
        ("Yashwant Rane", "1966-03-11", "male", "9820100137", "Vitawa, Thane", "mr", "", "main"),
        ("Aditi Joshi", "2003-09-25", "female", "9820100138", "Upvan, Thane", "mr", "", "main"),
        ("Tushar Shinde", "1988-11-04", "male", "9820100139", "Dombivli East", "mr", "", "main"),
        ("Nandini Kulkarni", "1974-01-07", "female", "9820100140", "Hiranandani Meadows, Thane", "mr", "", "ghod"),
    ];

    let mut patient_ids: Vec<String> = Vec::new();
    for (idx, (name, dob, sex, phone, addr, lang, guardian, br)) in patient_specs.iter().enumerate() {
        let pid = det_id(&format!("patient-{idx}"));
        let br_id = if *br == "ghod" { &b_ghod } else { &b_main };
        let br_code = if *br == "ghod" { "GBR" } else { "NAU" };
        let pnum = format!("CB-{br_code}-{:04}", idx + 1);
        let has_alert = if idx == 4 || idx == 12 { 1 } else { 0 };
        let g_rel = if !guardian.is_empty() { "Mother" } else { "" };
        let g_phone = if !guardian.is_empty() { *phone } else { "" };
        let ref_id = match idx % 4 {
            0 => &ref_wom,
            1 => &ref_web,
            2 => &ref_walk,
            _ => &ref_doc,
        };
        sqlx::query(
            "INSERT INTO patients (id, patient_number, primary_branch_id, full_name, date_of_birth, sex, phone, email,
             address_line1, city, state, pin_code, preferred_language, guardian_name, guardian_relation, guardian_phone,
             referral_source_id, contact_consent_sms, contact_consent_call, contact_consent_whatsapp_demo,
             privacy_notice_ack_at, has_medical_alert, status, created_by, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, '', ?, 'Thane', 'Maharashtra', '400602', ?, ?, ?, ?, ?, 1, 1, 1, ?, ?, 'active', ?, ?, ?)",
        )
        .bind(&pid)
        .bind(&pnum)
        .bind(br_id)
        .bind(name)
        .bind(dob)
        .bind(sex)
        .bind(phone)
        .bind(addr)
        .bind(lang)
        .bind(guardian)
        .bind(g_rel)
        .bind(g_phone)
        .bind(ref_id)
        .bind(&now)
        .bind(has_alert)
        .bind(&u_recep)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;

        // Seed medical history (explicitly distinguishing unknown vs none_reported vs present)
        let (alg_s, alg_d, med_s, med_d, cond_s, cond_d, alert_txt) = match idx {
            4 => ("present", "Penicillin (rash reported)", "present", "Amlodipine 5mg OD, Metformin 500mg BD", "present", "Hypertension, Type 2 DM", "ALLERGY: Penicillin · Check BP prior to surgical extraction"),
            12 => ("present", "NSAIDs (GI discomfort)", "present", "Ecosprin 75mg OD", "present", "Hypertension, CAD", "ALLERGY: NSAIDs · On low-dose aspirin"),
            0 => ("none_reported", "", "none_reported", "", "none_reported", "", ""),
            1 | 2 => ("none_reported", "", "none_reported", "", "none_reported", "", "Paediatric patient — guardian authority required"),
            _ if idx % 3 == 0 => ("unknown", "", "unknown", "", "unknown", "", ""),
            _ => ("none_reported", "", "none_reported", "", "none_reported", "", ""),
        };
        sqlx::query(
            "INSERT INTO medical_histories (id, patient_id, allergies_status, allergies_detail, medications_status, medications_detail,
             conditions_status, conditions_detail, alerts_text, dental_history, recorded_date, confirmed_by, confirmed_at, recorded_by, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'Previous routine dental checkup.', ?, ?, ?, ?, ?, ?)",
        )
        .bind(det_id(&format!("mh-{idx}")))
        .bind(&pid)
        .bind(alg_s)
        .bind(alg_d)
        .bind(med_s)
        .bind(med_d)
        .bind(cond_s)
        .bind(cond_d)
        .bind(alert_txt)
        .bind((today - Duration::days(30)).format("%Y-%m-%d").to_string())
        .bind(if alg_s == "unknown" { None } else { Some(&u_meera) })
        .bind(if alg_s == "unknown" { None } else { Some(&now) })
        .bind(&u_meera)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;

        patient_ids.push(pid);
    }

    // Family links: Aarav Joshi (1), Kavya Joshi (2), Sunita Joshi (3) share phone 9820111222
    for (p_a, p_b, rel) in [
        (&patient_ids[1], &patient_ids[2], "sibling"),
        (&patient_ids[2], &patient_ids[1], "sibling"),
        (&patient_ids[1], &patient_ids[3], "child"),
        (&patient_ids[3], &patient_ids[1], "parent"),
        (&patient_ids[2], &patient_ids[3], "child"),
        (&patient_ids[3], &patient_ids[2], "parent"),
    ] {
        sqlx::query(
            "INSERT INTO family_links (id, patient_id, related_patient_id, relationship, shares_phone, created_by, created_at)
             VALUES (?, ?, ?, ?, 1, ?, ?)",
        )
        .bind(det_id(&format!("fam-{p_a}-{p_b}")))
        .bind(p_a)
        .bind(p_b)
        .bind(rel)
        .bind(&u_recep)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Appointments: 6 weeks historical + today (leaving 10:00 Chair 2 FREE for the 5-minute sales demo!)
    let mut seeded_appt_ids: Vec<String> = Vec::new();
    for week_offset in (1..=6).rev() {
        for day_in_week in 0..4 {
            let days_ago = week_offset * 7 - day_in_week;
            let date_s = (today - Duration::days(days_ago)).format("%Y-%m-%d").to_string();
            let p_idx = ((week_offset * 5 + day_in_week) as usize) % 36 + 4;
            let pid = &patient_ids[p_idx];
            let br_id = if p_idx % 4 == 2 { &b_ghod } else { &b_main };
            let chair = if br_id == &b_ghod { &c3 } else if day_in_week % 2 == 0 { &c1 } else { &c2 };
            let dentist = if br_id == &b_ghod { &u_ananya } else if day_in_week % 2 == 0 { &u_meera } else { &u_rohan };
            let start = format!("{:02}:00", 10 + (day_in_week * 2));
            let end = format!("{:02}:30", 10 + (day_in_week * 2));
            let status = if week_offset == 1 && day_in_week == 3 { "no_show" } else { "checked_out" };
            let aid = det_id(&format!("hist-appt-{week_offset}-{day_in_week}"));
            seeded_appt_ids.push(aid.clone());
            sqlx::query(
                "INSERT INTO appointments (id, branch_id, patient_id, dentist_id, chair_id, procedure_id, appt_date, start_time, end_time, duration_minutes, reason, source, status, token_number, arrived_at, seated_at, checked_out_at, created_by, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 30, 'Routine dental visit', 'booked', ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&aid)
            .bind(br_id)
            .bind(pid)
            .bind(dentist)
            .bind(chair)
            .bind(&proc_ids["CONS01"])
            .bind(&date_s)
            .bind(&start)
            .bind(&end)
            .bind(status)
            .bind(format!("T-{:02}", day_in_week + 1))
            .bind(if status == "checked_out" { Some(&now) } else { None })
            .bind(if status == "checked_out" { Some(&now) } else { None })
            .bind(if status == "checked_out" { Some(&now) } else { None })
            .bind(&u_recep)
            .bind(&now)
            .bind(&now)
            .execute(pool)
            .await?;
        }
    }

    // Today's appointments (Chair 2 at 10:00–10:30 intentionally OPEN for live demo booking!)
    let today_appts = [
        ("today-1", &b_main, &patient_ids[4], &u_meera, &c1, "09:30", "10:00", 30, "Follow-up check", "arrived", "C1-01"),
        ("today-2", &b_main, &patient_ids[5], &u_meera, &c1, "10:30", "11:00", 30, "Crown cementation review", "scheduled", "C1-02"),
        ("today-3", &b_main, &patient_ids[7], &u_rohan, &c2, "11:00", "11:30", 30, "Consultation", "confirmed", "C2-01"),
        ("today-4", &b_main, &patient_ids[8], &u_meera, &c1, "11:30", "12:15", 45, "Scaling visit", "scheduled", "C1-03"),
        ("today-5", &b_main, &patient_ids[1], &u_rohan, &c2, "15:00", "15:30", 30, "Paediatric checkup", "scheduled", "C2-02"),
        ("today-6", &b_main, &patient_ids[10], &u_rohan, &c2, "09:00", "09:30", 30, "Routine consult", "no_show", "C2-00"),
        ("today-7", &b_ghod, &patient_ids[6], &u_ananya, &c3, "10:00", "10:30", 30, "Aligner review", "confirmed", "G1-01"),
        ("today-8", &b_ghod, &patient_ids[9], &u_ananya, &c4, "11:00", "11:30", 30, "Consultation", "scheduled", "G2-01"),
    ];
    let mut today_appt_map = std::collections::HashMap::new();
    for (key, bid, pid, dent, ch, st, en, dur, reason, status, tok) in today_appts {
        let id = det_id(key);
        today_appt_map.insert(key, id.clone());
        sqlx::query(
            "INSERT INTO appointments (id, branch_id, patient_id, dentist_id, chair_id, procedure_id, appt_date, start_time, end_time, duration_minutes, reason, source, status, token_number, arrived_at, created_by, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'booked', ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(bid)
        .bind(pid)
        .bind(dent)
        .bind(ch)
        .bind(&proc_ids["CONS01"])
        .bind(&today_s)
        .bind(st)
        .bind(en)
        .bind(dur)
        .bind(reason)
        .bind(status)
        .bind(tok)
        .bind(if status == "arrived" { Some(&now) } else { None })
        .bind(&u_recep)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Waitlist entries
    sqlx::query(
        "INSERT INTO waitlist_entries (id, branch_id, patient_id, preferred_dentist_id, preferred_date, preferred_time_window, duration_minutes, reason, priority, status, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, 'evening', 30, 'Tooth sensitivity follow-up', 'urgent', 'waiting', ?, ?, ?)",
    )
    .bind(det_id("wl-1"))
    .bind(&b_main)
    .bind(&patient_ids[11])
    .bind(&u_meera)
    .bind(&today_s)
    .bind(&u_recep)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO waitlist_entries (id, branch_id, patient_id, preferred_date, preferred_time_window, duration_minutes, reason, priority, status, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, 'any', 30, 'Routine cleaning slot', 'normal', 'waiting', ?, ?, ?)",
    )
    .bind(det_id("wl-2"))
    .bind(&b_main)
    .bind(&patient_ids[15])
    .bind(&today_s)
    .bind(&u_recep)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    // Tooth findings for mixed dentition demo (Aarav Joshi, patient 1) & adult patients (4, 5)
    for (key, pid, tooth, surf, cat, code, label, notes) in [
        ("tf-aarav-1", &patient_ids[1], "55", "O", "finding", "caries", "Occlusal enamel shadow", "Monitor and reinforce brushing"),
        ("tf-aarav-2", &patient_ids[1], "16", "WHOLE", "existing", "erupting", "Erupting permanent molar", "Mixed dentition chart example"),
        ("tf-raj-1", &patient_ids[4], "14", "M,O", "existing", "restoration", "Existing composite restoration", "Intact margins"),
        ("tf-raj-2", &patient_ids[4], "46", "WHOLE", "missing", "missing", "Previously extracted", "Edentulous space"),
        ("tf-snehal-1", &patient_ids[5], "26", "WHOLE", "completed", "rct", "Completed RCT", "Referred for zirconia crown"),
        ("tf-snehal-2", &patient_ids[5], "26", "WHOLE", "proposed", "crown", "Proposed zirconia crown", "Lab fabrication in progress"),
    ] {
        sqlx::query(
            "INSERT INTO tooth_findings (id, patient_id, branch_id, tooth_fdi, surfaces, category, condition_code, condition_label, notes, recorded_date, recorded_by, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(det_id(key))
        .bind(pid)
        .bind(&b_main)
        .bind(tooth)
        .bind(surf)
        .bind(cat)
        .bind(code)
        .bind(label)
        .bind(notes)
        .bind((today - Duration::days(14)).format("%Y-%m-%d").to_string())
        .bind(&u_meera)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Seeded signed clinical note + linked addendum for Snehal Kulkarni (patient 5)
    let note_snehal = det_id("note-snehal-1");
    let note_hash = sha256_hex("Snehal Kulkarni|26|Crown prep|Dr. Meera Deshmukh");
    sqlx::query(
        "INSERT INTO clinical_notes (id, patient_id, branch_id, appointment_id, note_type, visit_date, presenting_concern, examination, findings_text, diagnosis_text, procedure_notes, review_instructions, teeth_involved, author_id, status, signed_by, signed_at, attestation_text, content_hash, created_at, updated_at)
         VALUES (?, ?, ?, ?, 'procedure', ?, 'Crown preparation follow-up', 'Tooth 26 asymptomatic to percussion', 'Adequate coronal ferrule', 'Post-endodontic tooth 26', 'Tooth preparation and elastomeric impression completed for shade A2 zirconia crown.', 'Avoid sticky food on temporary crown; return for cementation.', '26', ?, 'signed', ?, ?, 'In-app practitioner attestation (not a certified digital signature)', ?, ?, ?)",
    )
    .bind(&note_snehal)
    .bind(&patient_ids[5])
    .bind(&b_main)
    .bind(&seeded_appt_ids[0])
    .bind((today - Duration::days(10)).format("%Y-%m-%d").to_string())
    .bind(&u_meera)
    .bind(&u_meera)
    .bind(&now)
    .bind(&note_hash)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    // Seeded treatment plan for Snehal Kulkarni (accepted crown)
    let plan_snehal = det_id("plan-snehal-1");
    let pi_snehal = det_id("pi-snehal-1");
    sqlx::query(
        "INSERT INTO treatment_plans (id, plan_number, patient_id, branch_id, title, option_group, option_label, plan_version, status, valid_until, notes, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, 'Crown Restoration Tooth 26', 'primary', 'Recommended', 1, 'accepted', ?, 'Includes lab fabrication', ?, ?, ?)",
    )
    .bind(&plan_snehal)
    .bind(format!("TP/NAU/{fy}/0001"))
    .bind(&patient_ids[5])
    .bind(&b_main)
    .bind((today + Duration::days(30)).format("%Y-%m-%d").to_string())
    .bind(&u_meera)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO treatment_plan_items (id, plan_id, plan_version, stage_order, stage_label, procedure_id, procedure_code, procedure_name, tooth_fdi, surfaces, provider_id, estimated_visits, quantity_milli, unit_fee_paise, concession_paise, line_total_paise, tax_profile_id, acceptance_status, work_status, completed_note_id, created_at, updated_at)
         VALUES (?, ?, 1, 1, 'Crown Fabrication', ?, 'CRWN01', 'Zirconia Crown (Lab Prosthesis)', '26', 'WHOLE', ?, 2, 1000, 950000, 0, 950000, ?, 'accepted', 'in_progress', ?, ?, ?)",
    )
    .bind(&pi_snehal)
    .bind(&plan_snehal)
    .bind(&proc_ids["CRWN01"])
    .bind(&u_meera)
    .bind(&tp_exempt)
    .bind(&note_snehal)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    // Consent linked to Snehal's plan
    sqlx::query(
        "INSERT INTO patient_consents (id, patient_id, branch_id, plan_id, plan_version, template_id, template_title, template_version, purpose, consent_text_snapshot, signer_name, signer_relation, guardian_authority_verified, status, content_hash, recorded_by, recorded_at)
         VALUES (?, ?, ?, ?, 1, ?, 'General Dental Examination & Procedure Consent', 'v1.0', 'treatment', 'I confirm the proposed dental procedure and fees were explained.', 'Snehal Kulkarni', 'self', 1, 'active', ?, ?, ?)",
    )
    .bind(det_id("consent-snehal-1"))
    .bind(&patient_ids[5])
    .bind(&b_main)
    .bind(&plan_snehal)
    .bind(&ct_general)
    .bind(sha256_hex("consent-snehal-1"))
    .bind(&u_meera)
    .bind(&now)
    .execute(pool)
    .await?;

    // Historical paid invoices + ONE UNPAID bill (Rajendra Gokhale, patient 4)
    let inv_unpaid = det_id("inv-unpaid-raj");
    let seller_snap = serde_json::json!({"clinic_name": "Thane Smiles Dental Care", "branch": "Naupada Main Clinic", "gstin": "27AADCT0000A1Z5", "state": "Maharashtra", "state_code": "27"}).to_string();
    for (idx, p_idx, amt, paid, status, days_ago, num_suffix) in [
        (0, 4, 3000_00, 1500_00, "part_paid", 12, "0001"), // unpaid ₹1,500 due!
        (1, 7, 1500_00, 1500_00, "paid", 20, "0002"),
        (2, 8, 1800_00, 1800_00, "paid", 15, "0003"),
        (3, 13, 500_00, 500_00, "paid", 9, "0004"),
        (4, 16, 1500_00, 1500_00, "paid", 6, "0005"),
    ] {
        let iid = if idx == 0 { inv_unpaid.clone() } else { det_id(&format!("seed-inv-{idx}")) };
        let inv_date = (today - Duration::days(days_ago)).format("%Y-%m-%d").to_string();
        let buyer_snap = serde_json::json!({"name": patient_specs[p_idx].0, "phone": patient_specs[p_idx].3}).to_string();
        let bal = amt - paid;
        sqlx::query(
            "INSERT INTO invoices (id, invoice_number, branch_id, patient_id, financial_year, doc_type, invoice_date, due_date, place_of_supply_state, place_of_supply_code, seller_snapshot_json, buyer_snapshot_json, subtotal_paise, discount_paise, taxable_paise, exempt_paise, cgst_paise, sgst_paise, igst_paise, round_off_paise, total_paise, allocated_advance_paise, paid_paise, credited_paise, balance_paise, status, created_by, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, 'bill_of_supply', ?, ?, 'Maharashtra', '27', ?, ?, ?, 0, 0, ?, 0, 0, 0, 0, ?, 0, ?, 0, ?, ?, ?, ?, ?)",
        )
        .bind(&iid)
        .bind(format!("BOS/NAU/{fy}/{num_suffix}"))
        .bind(&b_main)
        .bind(&patient_ids[p_idx])
        .bind(&fy)
        .bind(&inv_date)
        .bind(&today_s)
        .bind(&seller_snap)
        .bind(&buyer_snap)
        .bind(amt)
        .bind(amt)
        .bind(amt)
        .bind(paid)
        .bind(bal)
        .bind(status)
        .bind(&u_bill)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;

        sqlx::query(
            "INSERT INTO invoice_items (id, invoice_id, procedure_id, provider_id, tooth_label, description, hsn_sac, tax_treatment, quantity_milli, unit_rate_paise, gross_paise, discount_paise, taxable_paise, exempt_paise, line_total_paise, created_at)
             VALUES (?, ?, ?, ?, '', 'Dental care service', '999312', 'exempt', 1000, ?, ?, 0, 0, ?, ?, ?)",
        )
        .bind(det_id(&format!("seed-inv-item-{idx}")))
        .bind(&iid)
        .bind(&proc_ids["SCAL01"])
        .bind(&u_meera)
        .bind(amt)
        .bind(amt)
        .bind(amt)
        .bind(amt)
        .bind(&now)
        .execute(pool)
        .await?;

        sqlx::query(
            "INSERT INTO receipts (id, receipt_number, branch_id, patient_id, financial_year, receipt_date, receipt_type, invoice_id, payment_mode, reference_no, amount_paise, unallocated_paise, refunded_paise, received_by, created_at)
             VALUES (?, ?, ?, ?, ?, ?, 'invoice_payment', ?, ?, ?, ?, 0, 0, ?, ?)",
        )
        .bind(det_id(&format!("seed-rcp-{idx}")))
        .bind(format!("RCP/NAU/{fy}/{num_suffix}"))
        .bind(&b_main)
        .bind(&patient_ids[p_idx])
        .bind(&fy)
        .bind(&inv_date)
        .bind(&iid)
        .bind(if idx % 2 == 0 { "UPI" } else { "CASH" })
        .bind(if idx % 2 == 0 { format!("UPI-DEMO-{idx:04}") } else { String::new() })
        .bind(paid)
        .bind(&u_bill)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Seed an OVERDUE pending lab case linked to Snehal's crown & today's appointment!
    sqlx::query(
        "INSERT INTO lab_cases (id, case_number, branch_id, patient_id, plan_id, plan_item_id, lab_id, dentist_id, linked_appointment_id, tooth_fdi, prosthesis_type, material, shade, instructions, dispatch_date, due_date, lab_bill_paise, lab_bill_number, patient_fee_paise, status, created_by, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, '26', 'Full Coverage Crown', 'Monolithic Zirconia', 'A2', 'Verify distal contact and occlusion', ?, ?, 280000, 'APEX-4410', 950000, 'in_progress', ?, ?, ?)",
    )
    .bind(det_id("lab-case-overdue"))
    .bind(format!("LAB/NAU/{fy}/0001"))
    .bind(&b_main)
    .bind(&patient_ids[5])
    .bind(&plan_snehal)
    .bind(&pi_snehal)
    .bind(&lab_apex)
    .bind(&u_meera)
    .bind(&today_appt_map["today-2"])
    .bind((today - Duration::days(7)).format("%Y-%m-%d").to_string())
    .bind((today - Duration::days(2)).format("%Y-%m-%d").to_string()) // OVERDUE!
    .bind(&u_meera)
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;

    // Synthetic non-diagnostic SVG X-ray placeholder attachment
    let synth_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="320" viewBox="0 0 480 320">
      <rect width="480" height="320" fill="#232320"/>
      <rect x="20" y="20" width="440" height="280" fill="none" stroke="#8a857b" stroke-dasharray="6,4"/>
      <text x="240" y="140" fill="#e8e3d9" text-anchor="middle" font-family="sans-serif" font-size="18">SYNTHETIC NON-DIAGNOSTIC DEMO FILE</text>
      <text x="240" y="172" fill="#a8a298" text-anchor="middle" font-family="sans-serif" font-size="13">Placeholder Intraoral Reference · Tooth 26 · Not a real radiograph</text>
    </svg>"##;
    let stored_name = "demo_synthetic_tooth26.svg";
    fs::write(attachments_dir.join(stored_name), synth_svg.as_bytes())?;
    sqlx::query(
        "INSERT INTO documents (id, patient_id, branch_id, tooth_fdi, category, original_filename, stored_filename, mime_type, size_bytes, sha256_hash, description, is_demo_synthetic, uploaded_by, uploaded_at)
         VALUES (?, ?, ?, '26', 'xray', 'synthetic_demo_tooth26.svg', ?, 'image/svg+xml', ?, ?, 'Synthetic non-diagnostic placeholder file for demo', 1, ?, ?)",
    )
    .bind(det_id("doc-synth-26"))
    .bind(&patient_ids[5])
    .bind(&b_main)
    .bind(stored_name)
    .bind(synth_svg.len() as i64)
    .bind(sha256_hex(synth_svg))
    .bind(&u_meera)
    .bind(&now)
    .execute(pool)
    .await?;

    // Enquiries
    for (idx, name, phone, outcome, reason, follow) in [
        (0, "Ramesh Patil", "9820990001", "callback_requested", "", 1),
        (1, "Sonia Kapoor", "9820990002", "cost_concern", "Comparing implant quotes", 3),
        (2, "Devendra Kulkarni", "9820990003", "new", "", 0),
    ] {
        sqlx::query(
            "INSERT INTO enquiries (id, branch_id, full_name, phone, referral_source_id, concern_summary, call_outcome, non_conversion_reason, follow_up_date, assigned_to, status, created_by, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, 'General consultation enquiry', ?, ?, ?, ?, 'open', ?, ?, ?)",
        )
        .bind(det_id(&format!("enq-{idx}")))
        .bind(&b_main)
        .bind(name)
        .bind(phone)
        .bind(&ref_web)
        .bind(outcome)
        .bind(reason)
        .bind((today + Duration::days(follow)).format("%Y-%m-%d").to_string())
        .bind(&u_recep)
        .bind(&u_recep)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Recalls
    for (idx, p_idx, rtype, days, consented, status) in [
        (0, 4, "post_op", -1, 1, "pending"),
        (1, 5, "crown_review", 0, 1, "queued_preview"),
        (2, 7, "hygiene", 14, 1, "pending"),
        (3, 9, "hygiene", -5, 0, "opted_out"),
    ] {
        sqlx::query(
            "INSERT INTO recalls (id, branch_id, patient_id, recall_type, due_date, channel, consented, status, preview_message, created_by, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, 'sms_demo', ?, ?, 'Demo Preview: Reminder to schedule your routine dental review at Thane Smiles Dental Care.', ?, ?, ?)",
        )
        .bind(det_id(&format!("recall-{idx}")))
        .bind(&b_main)
        .bind(&patient_ids[p_idx])
        .bind(rtype)
        .bind((today + Duration::days(days)).format("%Y-%m-%d").to_string())
        .bind(consented)
        .bind(status)
        .bind(&u_recep)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Periodontal chart seed for Rajendra Gokhale (patient 4)
    let perio_entries = serde_json::json!([
        {"tooth": "16", "pd_mm": [3, 2, 3, 3, 2, 4], "rec_mm": [0, 0, 0, 0, 0, 1], "bop": [false, false, true, false, false, true], "mobility": 0},
        {"tooth": "11", "pd_mm": [2, 2, 2, 2, 2, 2], "rec_mm": [0, 0, 0, 0, 0, 0], "bop": [false, false, false, false, false, false], "mobility": 0},
        {"tooth": "36", "pd_mm": [4, 3, 4, 3, 3, 4], "rec_mm": [1, 0, 0, 0, 0, 1], "bop": [true, false, true, false, false, false], "mobility": 1}
    ]);
    sqlx::query(
        "INSERT INTO perio_charts (id, branch_id, patient_id, chart_date, examiner_id, unit, notes, entries_json, created_at)
         VALUES (?, ?, ?, ?, ?, 'mm', 'Baseline clinician-entered six-site chart (no automated diagnosis).', ?, ?)",
    )
    .bind(det_id("perio-raj-1"))
    .bind(&b_main)
    .bind(&patient_ids[4])
    .bind((today - Duration::days(21)).format("%Y-%m-%d").to_string())
    .bind(&u_meera)
    .bind(perio_entries.to_string())
    .bind(&now)
    .execute(pool)
    .await?;

    // Orthodontic case seed for Vikramaditya Rao (patient 6, Ghodbunder)
    let ortho_id = det_id("ortho-vikram-1");
    let sched = serde_json::json!([
        {"label": "Initial Advance", "amount_paise": 1500000, "due_date": (today - Duration::days(30)).format("%Y-%m-%d").to_string(), "paid": true},
        {"label": "Installment 2", "amount_paise": 1000000, "due_date": (today + Duration::days(30)).format("%Y-%m-%d").to_string(), "paid": false}
    ]);
    sqlx::query(
        "INSERT INTO ortho_cases (id, branch_id, patient_id, dentist_id, appliance_type, total_stages, current_stage, start_date, expected_end_date, missed_visits_count, status, installment_schedule_json, notes, created_at, updated_at)
         VALUES (?, ?, ?, ?, 'Clear Aligners (Upper & Lower)', 12, 3, ?, ?, 0, 'active', ?, 'Wear 22h/day; review every 4 weeks.', ?, ?)",
    )
    .bind(&ortho_id)
    .bind(&b_ghod)
    .bind(&patient_ids[6])
    .bind(&u_ananya)
    .bind((today - Duration::days(45)).format("%Y-%m-%d").to_string())
    .bind((today + Duration::days(270)).format("%Y-%m-%d").to_string())
    .bind(sched.to_string())
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    for st in 1..=6i64 {
        let st_status = if st < 3 { "completed" } else if st == 3 { "active" } else { "planned" };
        sqlx::query(
            "INSERT INTO ortho_stages (id, case_id, stage_number, stage_label, planned_date, completed_date, status, notes, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, '', ?)",
        )
        .bind(det_id(&format!("ortho-st-{st}")))
        .bind(&ortho_id)
        .bind(st)
        .bind(format!("Aligner Tray #{st}"))
        .bind((today - Duration::days(45 - st * 14)).format("%Y-%m-%d").to_string())
        .bind(if st < 3 { Some((today - Duration::days(45 - st * 14)).format("%Y-%m-%d").to_string()) } else { None })
        .bind(st_status)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    // Consumables, Batches & Sterilization (including a failed blocked cycle!)
    let cons_comp = det_id("cons-comp");
    let cons_gloves = det_id("cons-gloves");
    sqlx::query(
        "INSERT INTO consumables (id, branch_id, code, name, category, unit, reorder_level_milli, active, created_at)
         VALUES (?, ?, 'COMP-A2', 'Composite Syringe Shade A2', 'Restorative', 'syringe', 5000, 1, ?)",
    )
    .bind(&cons_comp)
    .bind(&b_main)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO consumables (id, branch_id, code, name, category, unit, reorder_level_milli, active, created_at)
         VALUES (?, ?, 'GLV-NIT-M', 'Nitrile Examination Gloves (M)', 'PPE', 'box', 4000, 1, ?)",
    )
    .bind(&cons_gloves)
    .bind(&b_main)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO consumable_batches (id, consumable_id, branch_id, batch_number, expiry_date, received_qty_milli, remaining_qty_milli, unit_cost_paise, received_date, received_by, created_at)
         VALUES (?, ?, ?, 'CMP-2601-A', ?, 10000, 3000, 145000, ?, ?, ?)",
    )
    .bind(det_id("batch-comp-1"))
    .bind(&cons_comp)
    .bind(&b_main)
    .bind((today + Duration::days(180)).format("%Y-%m-%d").to_string())
    .bind((today - Duration::days(60)).format("%Y-%m-%d").to_string())
    .bind(&u_asst)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO consumable_batches (id, consumable_id, branch_id, batch_number, expiry_date, received_qty_milli, remaining_qty_milli, unit_cost_paise, received_date, received_by, created_at)
         VALUES (?, ?, ?, 'GLV-EXP-09', ?, 8000, 2000, 42000, ?, ?, ?)",
    )
    .bind(det_id("batch-glv-1"))
    .bind(&cons_gloves)
    .bind(&b_main)
    .bind((today + Duration::days(12)).format("%Y-%m-%d").to_string()) // Expiring soon!
    .bind((today - Duration::days(90)).format("%Y-%m-%d").to_string())
    .bind(&u_asst)
    .bind(&now)
    .execute(pool)
    .await?;

    let iset_endo = det_id("iset-endo");
    let iset_exam = det_id("iset-exam");
    sqlx::query("INSERT INTO instrument_sets (id, branch_id, code, name, description, active) VALUES (?, ?, 'ENDO-01', 'Endodontic Handpiece & File Cassette', 'Rotary & hand instrumentation', 1)")
        .bind(&iset_endo).bind(&b_main).execute(pool).await?;
    sqlx::query("INSERT INTO instrument_sets (id, branch_id, code, name, description, active) VALUES (?, ?, 'EXAM-04', 'Diagnostic Mirror/Probe Set', 'Routine exam kit', 1)")
        .bind(&iset_exam).bind(&b_main).execute(pool).await?;

    sqlx::query(
        "INSERT INTO sterilization_cycles (id, branch_id, cycle_number, autoclave_name, instrument_set_id, cycle_date, temperature_c, pressure_kpa, duration_minutes, bi_indicator_result, ci_indicator_result, release_status, notes, operator_id, created_at)
         VALUES (?, ?, 'AC-2026-0101', 'Class-B Autoclave 1', ?, ?, 134, 210, 18, 'pass', 'pass', 'released', 'Cleared for chairside use', ?, ?)",
    )
    .bind(det_id("cycle-pass"))
    .bind(&b_main)
    .bind(&iset_exam)
    .bind(&today_s)
    .bind(&u_asst)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO sterilization_cycles (id, branch_id, cycle_number, autoclave_name, instrument_set_id, cycle_date, temperature_c, pressure_kpa, duration_minutes, bi_indicator_result, ci_indicator_result, release_status, notes, operator_id, created_at)
         VALUES (?, ?, 'AC-2026-0102', 'Class-B Autoclave 1', ?, ?, 121, 150, 12, 'fail', 'pass', 'blocked_failed', 'BI indicator failed — quarantined; release blocked per protocol.', ?, ?)",
    )
    .bind(det_id("cycle-fail"))
    .bind(&b_main)
    .bind(&iset_endo)
    .bind(&today_s)
    .bind(&u_asst)
    .bind(&now)
    .execute(pool)
    .await?;

    // Sample Change Request
    let cr_id = det_id("cr-sample-1");
    sqlx::query(
        "INSERT INTO change_requests (id, cr_number, client_name, requester_id, request_kind, module_key, title, business_reason, acceptance_criteria, status, quote_items_json, quote_one_time_paise, quote_recurring_paise, quote_notes, created_at, updated_at)
         VALUES (?, ?, 'Thane Smiles Dental Care', ?, 'custom_feature', NULL, 'Marathi SMS Reminder Templates', 'Serve Marathi-speaking families in Naupada with preferred-language preview templates.', 'Admin can edit Marathi text per recall type; preview displays correctly in UTF-8.', 'quoted', ?, 350000, 0, 'Demo illustrative estimate only — not a commercial rate.', ?, ?)",
    )
    .bind(&cr_id)
    .bind(format!("CR-{fy}-0001"))
    .bind(&u_buyer)
    .bind(serde_json::json!([{"description": "Template editor localization & QA (Demo)", "basis": "one_time", "amount_paise": 350000}]).to_string())
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    sqlx::query(
        "INSERT INTO change_request_events (id, cr_id, action, from_status, to_status, note, actor_id, created_at)
         VALUES (?, ?, 'quoted', 'submitted', 'quoted', 'Illustrative INR demo quote attached.', ?, ?)",
    )
    .bind(det_id("cr-ev-1"))
    .bind(&cr_id)
    .bind(&u_vendor)
    .bind(&now)
    .execute(pool)
    .await?;

    // Sample Extension Module feedback record
    sqlx::query(
        "INSERT INTO patient_feedback (id, branch_id, patient_id, rating, category, comment, submitted_at, recorded_by)
         VALUES (?, ?, ?, 5, 'front_desk', 'Clear scheduling and minimal waiting time.', ?, ?)",
    )
    .bind(det_id("fb-1"))
    .bind(&b_main)
    .bind(&patient_ids[7])
    .bind(&now)
    .bind(&u_recep)
    .execute(pool)
    .await?;

    // Pre-seed document series counters past seeded records
    for (doc_type, next_num) in [
        ("patient", 41),
        ("estimate", 2),
        ("bill_of_supply", 6),
        ("receipt", 6),
        ("lab_case", 2),
        ("cr", 2),
    ] {
        sqlx::query(
            "INSERT OR REPLACE INTO document_series (id, branch_id, financial_year, doc_type, prefix, next_number, padding)
             VALUES (?, ?, ?, ?, ?, ?, 4)",
        )
        .bind(det_id(&format!("series-{doc_type}")))
        .bind(&b_main)
        .bind(&fy)
        .bind(doc_type)
        .bind(crate::db::series::default_prefix(doc_type))
        .bind(next_num)
        .execute(pool)
        .await?;
    }

    crate::audit::log_system_audit(
        pool,
        "installation",
        inst_id,
        "demo_seeded",
        "Repeatable fictional Thane Smiles Dental Care dataset initialized.",
        serde_json::json!({"patients": 40, "branches": 2, "chairs": 4}),
    )
    .await;

    Ok(())
}
