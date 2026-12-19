-- Chairbook Schema v1 (0001_initial_schema.sql)
-- All money in integer paise, quantities in milli-units (1000 = 1.000), rates in basis points (10000 = 100.00%).
-- Timestamps stored in UTC ISO-8601; date-only business dates stored in YYYY-MM-DD (Asia/Kolkata).

PRAGMA foreign_keys = ON;

-- =====================================================================
-- 1. Installation, Clinic Identity, Branches & Licensing
-- =====================================================================

CREATE TABLE IF NOT EXISTS installation_meta (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    installation_id TEXT NOT NULL UNIQUE,
    product TEXT NOT NULL DEFAULT 'chairbook',
    mode TEXT NOT NULL CHECK (mode IN ('demo', 'customer')) DEFAULT 'demo',
    clinic_name TEXT NOT NULL,
    legal_name TEXT NOT NULL,
    tagline TEXT NOT NULL DEFAULT '',
    logo_text TEXT NOT NULL DEFAULT 'CB',
    phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    website TEXT NOT NULL DEFAULT '',
    gstin TEXT NOT NULL DEFAULT '',
    pan TEXT NOT NULL DEFAULT '',
    default_currency TEXT NOT NULL DEFAULT 'INR',
    timezone TEXT NOT NULL DEFAULT 'Asia/Kolkata',
    fy_start_month INTEGER NOT NULL DEFAULT 4 CHECK (fy_start_month BETWEEN 1 AND 12),
    stationery_header TEXT NOT NULL DEFAULT '',
    stationery_footer TEXT NOT NULL DEFAULT '',
    privacy_notice TEXT NOT NULL DEFAULT '',
    default_slot_minutes INTEGER NOT NULL DEFAULT 30 CHECK (default_slot_minutes BETWEEN 10 AND 120),
    idle_lock_minutes INTEGER NOT NULL DEFAULT 15 CHECK (idle_lock_minutes BETWEEN 1 AND 120),
    backup_dir TEXT NOT NULL DEFAULT 'backups',
    backup_retention_count INTEGER NOT NULL DEFAULT 14,
    last_backup_at TEXT,
    last_backup_status TEXT,
    presenter_bundle_override TEXT, -- JSON array of module keys in demo mode only; NULL = use license
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS branches (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    address_line1 TEXT NOT NULL,
    address_line2 TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL,
    state TEXT NOT NULL,
    state_code TEXT NOT NULL,
    pin_code TEXT NOT NULL,
    phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    gstin TEXT NOT NULL DEFAULT '',
    is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0, 1)),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chairs (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    display_order INTEGER NOT NULL DEFAULT 1,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(branch_id, code)
);

CREATE TABLE IF NOT EXISTS clinic_hours (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    day_of_week INTEGER NOT NULL CHECK (day_of_week BETWEEN 0 AND 6), -- 0=Mon .. 6=Sun
    is_open INTEGER NOT NULL DEFAULT 1 CHECK (is_open IN (0, 1)),
    open_time TEXT NOT NULL,  -- HH:MM
    close_time TEXT NOT NULL, -- HH:MM
    break_start TEXT,
    break_end TEXT,
    UNIQUE(branch_id, day_of_week)
);

-- =====================================================================
-- 2. Users, Roles, Sessions & Branch Scoping
-- =====================================================================

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    full_name TEXT NOT NULL,
    email TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN (
        'clinic_owner', 'dentist', 'assistant', 'receptionist',
        'billing', 'auditor', 'buyer', 'vendor', 'admin_only'
    )),
    can_sign_clinical INTEGER NOT NULL DEFAULT 0 CHECK (can_sign_clinical IN (0, 1)),
    registration_number TEXT NOT NULL DEFAULT '',
    registration_council TEXT NOT NULL DEFAULT '',
    speciality TEXT NOT NULL DEFAULT '',
    qualification TEXT NOT NULL DEFAULT '',
    default_branch_id TEXT REFERENCES branches(id),
    all_branches_access INTEGER NOT NULL DEFAULT 0 CHECK (all_branches_access IN (0, 1)),
    is_practitioner INTEGER NOT NULL DEFAULT 0 CHECK (is_practitioner IN (0, 1)),
    failed_login_attempts INTEGER NOT NULL DEFAULT 0,
    locked_until TEXT,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS user_branches (
    user_id TEXT NOT NULL REFERENCES users(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    PRIMARY KEY (user_id, branch_id)
);

CREATE TABLE IF NOT EXISTS staff_leave (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id),
    branch_id TEXT REFERENCES branches(id),
    start_date TEXT NOT NULL, -- YYYY-MM-DD
    end_date TEXT NOT NULL,   -- YYYY-MM-DD
    start_time TEXT,          -- optional HH:MM
    end_time TEXT,            -- optional HH:MM
    reason TEXT NOT NULL DEFAULT '',
    approved INTEGER NOT NULL DEFAULT 1 CHECK (approved IN (0, 1)),
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id),
    token_hash TEXT NOT NULL UNIQUE,
    csrf_token TEXT NOT NULL,
    channel TEXT NOT NULL DEFAULT 'web' CHECK (channel IN ('web', 'mobile', 'api')),
    device_label TEXT NOT NULL DEFAULT 'browser',
    active_branch_id TEXT REFERENCES branches(id),
    is_locked INTEGER NOT NULL DEFAULT 0 CHECK (is_locked IN (0, 1)),
    created_at TEXT NOT NULL,
    last_seen_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    revoked_at TEXT
);

-- =====================================================================
-- 3. Master Data (Procedures, Tax Profiles, Labs, Referrals, Consents, Series)
-- =====================================================================

CREATE TABLE IF NOT EXISTS tax_profiles (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    supply_type TEXT NOT NULL CHECK (supply_type IN ('service', 'goods')),
    hsn_sac TEXT NOT NULL DEFAULT '',
    tax_treatment TEXT NOT NULL CHECK (tax_treatment IN ('exempt', 'taxable', 'nil_rated', 'non_gst', 'review_required')),
    cgst_bps INTEGER NOT NULL DEFAULT 0 CHECK (cgst_bps >= 0),
    sgst_bps INTEGER NOT NULL DEFAULT 0 CHECK (sgst_bps >= 0),
    igst_bps INTEGER NOT NULL DEFAULT 0 CHECK (igst_bps >= 0),
    price_includes_tax INTEGER NOT NULL DEFAULT 0 CHECK (price_includes_tax IN (0, 1)),
    effective_from TEXT NOT NULL, -- YYYY-MM-DD
    effective_to TEXT,
    is_demo_illustrative INTEGER NOT NULL DEFAULT 1 CHECK (is_demo_illustrative IN (0, 1)),
    notes TEXT NOT NULL DEFAULT '',
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS procedures (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE, -- normalized uppercase
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    default_fee_paise INTEGER NOT NULL CHECK (default_fee_paise >= 0),
    default_duration_minutes INTEGER NOT NULL DEFAULT 30 CHECK (default_duration_minutes BETWEEN 5 AND 360),
    requires_tooth INTEGER NOT NULL DEFAULT 0 CHECK (requires_tooth IN (0, 1)),
    allow_multi_tooth INTEGER NOT NULL DEFAULT 1 CHECK (allow_multi_tooth IN (0, 1)),
    tax_profile_id TEXT REFERENCES tax_profiles(id),
    billable_by_default INTEGER NOT NULL DEFAULT 1 CHECK (billable_by_default IN (0, 1)),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS branch_procedure_fees (
    branch_id TEXT NOT NULL REFERENCES branches(id),
    procedure_id TEXT NOT NULL REFERENCES procedures(id),
    fee_paise INTEGER NOT NULL CHECK (fee_paise >= 0),
    updated_at TEXT NOT NULL,
    PRIMARY KEY (branch_id, procedure_id)
);

CREATE TABLE IF NOT EXISTS laboratories (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    contact_person TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    turnaround_days INTEGER NOT NULL DEFAULT 5,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS referral_sources (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('walk_in', 'word_of_mouth', 'doctor_referral', 'online', 'camp', 'other')),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS consent_templates (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    procedure_category TEXT NOT NULL DEFAULT 'general',
    version_label TEXT NOT NULL DEFAULT 'v1.0',
    body_text TEXT NOT NULL,
    requires_guardian_under_age INTEGER NOT NULL DEFAULT 18,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS payment_modes (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    label TEXT NOT NULL,
    requires_reference INTEGER NOT NULL DEFAULT 0 CHECK (requires_reference IN (0, 1)),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

CREATE TABLE IF NOT EXISTS document_series (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    financial_year TEXT NOT NULL, -- e.g. '2026-27'
    doc_type TEXT NOT NULL CHECK (doc_type IN ('patient', 'invoice', 'bill_of_supply', 'receipt', 'credit_note', 'debit_note', 'refund', 'estimate', 'lab_case', 'prescription', 'referral', 'summary', 'cr')),
    prefix TEXT NOT NULL,
    next_number INTEGER NOT NULL DEFAULT 1 CHECK (next_number >= 1),
    padding INTEGER NOT NULL DEFAULT 4,
    UNIQUE(branch_id, financial_year, doc_type)
);

-- =====================================================================
-- 4. Enquiries, Patients, Family Links, Merges & Privacy Requests
-- =====================================================================

CREATE TABLE IF NOT EXISTS patients (
    id TEXT PRIMARY KEY,
    patient_number TEXT NOT NULL UNIQUE,
    primary_branch_id TEXT NOT NULL REFERENCES branches(id),
    full_name TEXT NOT NULL,
    date_of_birth TEXT, -- YYYY-MM-DD
    sex TEXT NOT NULL DEFAULT 'unspecified' CHECK (sex IN ('female', 'male', 'other', 'unspecified')),
    phone TEXT NOT NULL DEFAULT '',
    alternate_phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    address_line1 TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL DEFAULT 'Maharashtra',
    pin_code TEXT NOT NULL DEFAULT '',
    preferred_language TEXT NOT NULL DEFAULT 'en',
    guardian_name TEXT NOT NULL DEFAULT '',
    guardian_relation TEXT NOT NULL DEFAULT '',
    guardian_phone TEXT NOT NULL DEFAULT '',
    referral_source_id TEXT REFERENCES referral_sources(id),
    referral_notes TEXT NOT NULL DEFAULT '',
    contact_consent_sms INTEGER NOT NULL DEFAULT 0 CHECK (contact_consent_sms IN (0, 1)),
    contact_consent_call INTEGER NOT NULL DEFAULT 1 CHECK (contact_consent_call IN (0, 1)),
    contact_consent_whatsapp_demo INTEGER NOT NULL DEFAULT 0 CHECK (contact_consent_whatsapp_demo IN (0, 1)),
    marketing_opt_out INTEGER NOT NULL DEFAULT 0 CHECK (marketing_opt_out IN (0, 1)),
    privacy_notice_ack_at TEXT,
    legal_hold INTEGER NOT NULL DEFAULT 0 CHECK (legal_hold IN (0, 1)),
    legal_hold_reason TEXT NOT NULL DEFAULT '',
    retention_until TEXT,
    -- Clinical alert summary flags only (no detailed clinical notes exposed to reception)
    has_medical_alert INTEGER NOT NULL DEFAULT 0 CHECK (has_medical_alert IN (0, 1)),
    merged_into_patient_id TEXT REFERENCES patients(id),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'merged', 'deceased')),
    version INTEGER NOT NULL DEFAULT 1,
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS family_links (
    id TEXT PRIMARY KEY,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    related_patient_id TEXT NOT NULL REFERENCES patients(id),
    relationship TEXT NOT NULL, -- e.g. sibling, parent, child, spouse
    shares_phone INTEGER NOT NULL DEFAULT 1 CHECK (shares_phone IN (0, 1)),
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL,
    CHECK (patient_id <> related_patient_id),
    UNIQUE(patient_id, related_patient_id)
);

CREATE TABLE IF NOT EXISTS patient_merge_history (
    id TEXT PRIMARY KEY,
    source_patient_id TEXT NOT NULL REFERENCES patients(id),
    target_patient_id TEXT NOT NULL REFERENCES patients(id),
    source_patient_number TEXT NOT NULL,
    target_patient_number TEXT NOT NULL,
    reason TEXT NOT NULL,
    snapshot_json TEXT NOT NULL,
    merged_by TEXT NOT NULL REFERENCES users(id),
    merged_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS enquiries (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    full_name TEXT NOT NULL,
    phone TEXT NOT NULL,
    email TEXT NOT NULL DEFAULT '',
    referral_source_id TEXT REFERENCES referral_sources(id),
    concern_summary TEXT NOT NULL DEFAULT '',
    call_outcome TEXT NOT NULL DEFAULT 'new' CHECK (call_outcome IN ('new', 'callback_requested', 'booked', 'converted', 'not_interested', 'unreachable', 'cost_concern', 'location_issue', 'postponed')),
    non_conversion_reason TEXT NOT NULL DEFAULT '',
    follow_up_date TEXT,
    assigned_to TEXT REFERENCES users(id),
    converted_patient_id TEXT REFERENCES patients(id),
    converted_appointment_id TEXT,
    notes TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'follow_up', 'converted', 'closed')),
    version INTEGER NOT NULL DEFAULT 1,
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS privacy_requests (
    id TEXT PRIMARY KEY,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    request_type TEXT NOT NULL CHECK (request_type IN ('access', 'correction', 'record_release', 'consent_withdrawal', 'erasure_review')),
    requester_name TEXT NOT NULL,
    requester_authority TEXT NOT NULL,
    scope_description TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'received' CHECK (status IN ('received', 'under_review', 'approved', 'delivered', 'rejected')),
    due_date TEXT,
    approved_by TEXT REFERENCES users(id),
    approved_at TEXT,
    delivered_at TEXT,
    acknowledgement_note TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- =====================================================================
-- 5. Appointments, Waitlist & Walk-in Queue
-- =====================================================================

CREATE TABLE IF NOT EXISTS appointments (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    dentist_id TEXT NOT NULL REFERENCES users(id),
    chair_id TEXT NOT NULL REFERENCES chairs(id),
    procedure_id TEXT REFERENCES procedures(id),
    appt_date TEXT NOT NULL,       -- YYYY-MM-DD (Asia/Kolkata)
    start_time TEXT NOT NULL,      -- HH:MM (24h)
    end_time TEXT NOT NULL,        -- HH:MM (24h)
    duration_minutes INTEGER NOT NULL CHECK (duration_minutes BETWEEN 5 AND 360),
    reason TEXT NOT NULL DEFAULT '', -- non-clinical operational reason
    source TEXT NOT NULL DEFAULT 'booked' CHECK (source IN ('booked', 'walk_in', 'waitlist', 'recurrence', 'follow_up')),
    recurrence_group_id TEXT,
    status TEXT NOT NULL DEFAULT 'scheduled' CHECK (status IN (
        'scheduled', 'confirmed', 'arrived', 'in_chair', 'checked_out', 'cancelled', 'no_show'
    )),
    token_number TEXT NOT NULL DEFAULT '', -- privacy-safe waiting display token (e.g. 'C2-04')
    arrived_at TEXT,
    seated_at TEXT,
    checked_out_at TEXT,
    cancellation_reason TEXT NOT NULL DEFAULT '',
    linked_plan_stage_id TEXT,
    version INTEGER NOT NULL DEFAULT 1,
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (start_time < end_time)
);

CREATE TABLE IF NOT EXISTS waitlist_entries (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    preferred_dentist_id TEXT REFERENCES users(id),
    preferred_chair_id TEXT REFERENCES chairs(id),
    preferred_date TEXT,
    preferred_time_window TEXT NOT NULL DEFAULT 'any',
    duration_minutes INTEGER NOT NULL DEFAULT 30,
    reason TEXT NOT NULL DEFAULT '',
    priority TEXT NOT NULL DEFAULT 'normal' CHECK (priority IN ('normal', 'urgent')),
    status TEXT NOT NULL DEFAULT 'waiting' CHECK (status IN ('waiting', 'booked', 'cancelled')),
    booked_appointment_id TEXT REFERENCES appointments(id),
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- =====================================================================
-- 6. Clinical Records, Medical History, FDI Odontogram & Notes Signing
-- =====================================================================

CREATE TABLE IF NOT EXISTS medical_histories (
    id TEXT PRIMARY KEY,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    allergies_status TEXT NOT NULL DEFAULT 'unknown' CHECK (allergies_status IN ('unknown', 'none_reported', 'present')),
    allergies_detail TEXT NOT NULL DEFAULT '',
    medications_status TEXT NOT NULL DEFAULT 'unknown' CHECK (medications_status IN ('unknown', 'none_reported', 'present')),
    medications_detail TEXT NOT NULL DEFAULT '',
    conditions_status TEXT NOT NULL DEFAULT 'unknown' CHECK (conditions_status IN ('unknown', 'none_reported', 'present')),
    conditions_detail TEXT NOT NULL DEFAULT '',
    alerts_text TEXT NOT NULL DEFAULT '',
    dental_history TEXT NOT NULL DEFAULT '',
    recorded_date TEXT NOT NULL,
    confirmed_by TEXT REFERENCES users(id),
    confirmed_at TEXT,
    recorded_by TEXT NOT NULL REFERENCES users(id),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tooth_findings (
    id TEXT PRIMARY KEY,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    appointment_id TEXT REFERENCES appointments(id),
    tooth_fdi TEXT NOT NULL, -- '11'..'48', '51'..'85', or 'ALL'/'NONE' for arch/whole-mouth
    surfaces TEXT NOT NULL DEFAULT 'WHOLE', -- comma-separated e.g. 'M,O,D' or 'WHOLE'
    category TEXT NOT NULL CHECK (category IN ('existing', 'finding', 'proposed', 'completed', 'watch', 'missing')),
    condition_code TEXT NOT NULL, -- e.g. caries, restoration, crown, rct, missing, calculus, fracture
    condition_label TEXT NOT NULL,
    severity TEXT NOT NULL DEFAULT 'unspecified',
    notes TEXT NOT NULL DEFAULT '',
    recorded_date TEXT NOT NULL,
    linked_plan_item_id TEXT,
    linked_note_id TEXT,
    superseded_by_id TEXT REFERENCES tooth_findings(id),
    recorded_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS clinical_notes (
    id TEXT PRIMARY KEY,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    appointment_id TEXT REFERENCES appointments(id),
    note_type TEXT NOT NULL CHECK (note_type IN ('exam', 'progress', 'procedure', 'review', 'addendum')),
    parent_note_id TEXT REFERENCES clinical_notes(id),
    addendum_reason TEXT NOT NULL DEFAULT '',
    visit_date TEXT NOT NULL,
    presenting_concern TEXT NOT NULL DEFAULT '',
    examination TEXT NOT NULL DEFAULT '',
    findings_text TEXT NOT NULL DEFAULT '',
    diagnosis_text TEXT NOT NULL DEFAULT '',
    procedure_notes TEXT NOT NULL DEFAULT '',
    review_instructions TEXT NOT NULL DEFAULT '',
    teeth_involved TEXT NOT NULL DEFAULT '', -- comma-separated FDI or 'NONE'
    author_id TEXT NOT NULL REFERENCES users(id),
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'signed')),
    signed_by TEXT REFERENCES users(id),
    signed_at TEXT,
    attestation_text TEXT NOT NULL DEFAULT '',
    content_hash TEXT NOT NULL DEFAULT '',
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Enforce immutability of signed clinical notes at DB level
CREATE TRIGGER IF NOT EXISTS trg_clinical_notes_immutable
BEFORE UPDATE ON clinical_notes
WHEN OLD.status = 'signed'
BEGIN
    SELECT RAISE(ABORT, 'Signed clinical notes are immutable; add a signed addendum instead');
END;

CREATE TRIGGER IF NOT EXISTS trg_clinical_notes_no_delete
BEFORE DELETE ON clinical_notes
WHEN OLD.status = 'signed'
BEGIN
    SELECT RAISE(ABORT, 'Signed clinical notes cannot be deleted');
END;

-- =====================================================================
-- 7. Versioned Treatment Plans, Stages & Exact-Version Consent
-- =====================================================================

CREATE TABLE IF NOT EXISTS treatment_plans (
    id TEXT PRIMARY KEY,
    plan_number TEXT NOT NULL UNIQUE,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    title TEXT NOT NULL,
    option_group TEXT NOT NULL DEFAULT 'primary', -- allows alternative options
    option_label TEXT NOT NULL DEFAULT 'Recommended',
    plan_version INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'presented', 'partially_accepted', 'accepted', 'declined', 'superseded', 'completed', 'cancelled')),
    valid_until TEXT,
    concession_paise INTEGER NOT NULL DEFAULT 0 CHECK (concession_paise >= 0),
    concession_reason TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL REFERENCES users(id),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS treatment_plan_items (
    id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL REFERENCES treatment_plans(id),
    plan_version INTEGER NOT NULL DEFAULT 1,
    stage_order INTEGER NOT NULL DEFAULT 1,
    stage_label TEXT NOT NULL DEFAULT 'Stage 1',
    procedure_id TEXT REFERENCES procedures(id),
    procedure_code TEXT NOT NULL,
    procedure_name TEXT NOT NULL,
    tooth_fdi TEXT NOT NULL DEFAULT 'NONE', -- single, comma-sep multi-tooth, or 'NONE'
    surfaces TEXT NOT NULL DEFAULT 'WHOLE',
    provider_id TEXT REFERENCES users(id),
    estimated_visits INTEGER NOT NULL DEFAULT 1,
    quantity_milli INTEGER NOT NULL DEFAULT 1000 CHECK (quantity_milli > 0),
    unit_fee_paise INTEGER NOT NULL CHECK (unit_fee_paise >= 0),
    concession_paise INTEGER NOT NULL DEFAULT 0 CHECK (concession_paise >= 0),
    line_total_paise INTEGER NOT NULL CHECK (line_total_paise >= 0),
    tax_profile_id TEXT REFERENCES tax_profiles(id),
    acceptance_status TEXT NOT NULL DEFAULT 'proposed' CHECK (acceptance_status IN ('proposed', 'accepted', 'refused', 'deferred')),
    work_status TEXT NOT NULL DEFAULT 'planned' CHECK (work_status IN ('planned', 'scheduled', 'in_progress', 'completed', 'cancelled')),
    completed_at TEXT,
    completed_by TEXT REFERENCES users(id),
    completed_note_id TEXT REFERENCES clinical_notes(id),
    follow_up_date TEXT,
    billed_invoice_item_id TEXT,
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS patient_consents (
    id TEXT PRIMARY KEY,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    plan_id TEXT REFERENCES treatment_plans(id),
    plan_version INTEGER,
    template_id TEXT REFERENCES consent_templates(id),
    template_title TEXT NOT NULL,
    template_version TEXT NOT NULL,
    purpose TEXT NOT NULL DEFAULT 'treatment',
    consent_text_snapshot TEXT NOT NULL,
    signer_name TEXT NOT NULL,
    signer_relation TEXT NOT NULL DEFAULT 'self', -- 'self' or guardian relation
    guardian_authority_verified INTEGER NOT NULL DEFAULT 0 CHECK (guardian_authority_verified IN (0, 1)),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'superseded', 'withdrawn')),
    withdrawn_at TEXT,
    withdrawal_reason TEXT NOT NULL DEFAULT '',
    content_hash TEXT NOT NULL,
    recorded_by TEXT NOT NULL REFERENCES users(id),
    recorded_at TEXT NOT NULL
);

-- =====================================================================
-- 8. Protected Documents, Prescriptions, Referrals & Visit Summaries
-- =====================================================================

CREATE TABLE IF NOT EXISTS documents (
    id TEXT PRIMARY KEY,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    appointment_id TEXT REFERENCES appointments(id),
    tooth_fdi TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL CHECK (category IN ('photo', 'xray', 'pdf', 'consent_scan', 'other')),
    original_filename TEXT NOT NULL,
    stored_filename TEXT NOT NULL UNIQUE,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    sha256_hash TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    is_demo_synthetic INTEGER NOT NULL DEFAULT 0 CHECK (is_demo_synthetic IN (0, 1)),
    uploaded_by TEXT NOT NULL REFERENCES users(id),
    uploaded_at TEXT NOT NULL,
    archived_at TEXT
);

CREATE TABLE IF NOT EXISTS clinical_documents (
    id TEXT PRIMARY KEY,
    doc_number TEXT NOT NULL UNIQUE,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    appointment_id TEXT REFERENCES appointments(id),
    doc_type TEXT NOT NULL CHECK (doc_type IN ('prescription', 'referral', 'visit_summary')),
    title TEXT NOT NULL,
    body_text TEXT NOT NULL,
    items_json TEXT NOT NULL DEFAULT '[]', -- clinician-authored structured Rx items
    author_id TEXT NOT NULL REFERENCES users(id),
    author_name_snapshot TEXT NOT NULL,
    author_reg_snapshot TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'signed')),
    signed_by TEXT REFERENCES users(id),
    signed_at TEXT,
    attestation_text TEXT NOT NULL DEFAULT '',
    content_hash TEXT NOT NULL DEFAULT '',
    parent_doc_id TEXT REFERENCES clinical_documents(id),
    amendment_reason TEXT NOT NULL DEFAULT '',
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TRIGGER IF NOT EXISTS trg_clinical_docs_immutable
BEFORE UPDATE ON clinical_documents
WHEN OLD.status = 'signed'
BEGIN
    SELECT RAISE(ABORT, 'Signed clinical documents are immutable; issue an amended document instead');
END;

-- =====================================================================
-- 9. Billing: Invoices, Advances, Allocations, Payments, Credit Notes, Refunds, Closing
-- =====================================================================

CREATE TABLE IF NOT EXISTS invoices (
    id TEXT PRIMARY KEY,
    invoice_number TEXT NOT NULL UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    financial_year TEXT NOT NULL,
    doc_type TEXT NOT NULL CHECK (doc_type IN ('tax_invoice', 'bill_of_supply')),
    invoice_date TEXT NOT NULL, -- YYYY-MM-DD
    due_date TEXT,
    place_of_supply_state TEXT NOT NULL,
    place_of_supply_code TEXT NOT NULL,
    seller_snapshot_json TEXT NOT NULL,
    buyer_snapshot_json TEXT NOT NULL,
    subtotal_paise INTEGER NOT NULL CHECK (subtotal_paise >= 0),
    discount_paise INTEGER NOT NULL DEFAULT 0 CHECK (discount_paise >= 0),
    discount_reason TEXT NOT NULL DEFAULT '',
    discount_approved_by TEXT REFERENCES users(id),
    taxable_paise INTEGER NOT NULL DEFAULT 0 CHECK (taxable_paise >= 0),
    exempt_paise INTEGER NOT NULL DEFAULT 0 CHECK (exempt_paise >= 0),
    cgst_paise INTEGER NOT NULL DEFAULT 0 CHECK (cgst_paise >= 0),
    sgst_paise INTEGER NOT NULL DEFAULT 0 CHECK (sgst_paise >= 0),
    igst_paise INTEGER NOT NULL DEFAULT 0 CHECK (igst_paise >= 0),
    round_off_paise INTEGER NOT NULL DEFAULT 0,
    total_paise INTEGER NOT NULL CHECK (total_paise >= 0),
    allocated_advance_paise INTEGER NOT NULL DEFAULT 0 CHECK (allocated_advance_paise >= 0),
    paid_paise INTEGER NOT NULL DEFAULT 0 CHECK (paid_paise >= 0),
    credited_paise INTEGER NOT NULL DEFAULT 0 CHECK (credited_paise >= 0),
    balance_paise INTEGER NOT NULL CHECK (balance_paise >= 0),
    status TEXT NOT NULL DEFAULT 'issued' CHECK (status IN ('issued', 'part_paid', 'paid', 'credited', 'voided')),
    notes TEXT NOT NULL DEFAULT '',
    created_by TEXT NOT NULL REFERENCES users(id),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS invoice_items (
    id TEXT PRIMARY KEY,
    invoice_id TEXT NOT NULL REFERENCES invoices(id),
    plan_item_id TEXT UNIQUE REFERENCES treatment_plan_items(id), -- prevents duplicate billing of same plan stage!
    appointment_id TEXT REFERENCES appointments(id),
    procedure_id TEXT REFERENCES procedures(id),
    provider_id TEXT REFERENCES users(id),
    tooth_label TEXT NOT NULL DEFAULT '', -- non-sensitive label for billing only
    description TEXT NOT NULL,
    hsn_sac TEXT NOT NULL DEFAULT '',
    tax_treatment TEXT NOT NULL,
    quantity_milli INTEGER NOT NULL DEFAULT 1000,
    unit_rate_paise INTEGER NOT NULL,
    gross_paise INTEGER NOT NULL,
    discount_paise INTEGER NOT NULL DEFAULT 0,
    taxable_paise INTEGER NOT NULL,
    exempt_paise INTEGER NOT NULL,
    cgst_bps INTEGER NOT NULL DEFAULT 0,
    sgst_bps INTEGER NOT NULL DEFAULT 0,
    igst_bps INTEGER NOT NULL DEFAULT 0,
    cgst_paise INTEGER NOT NULL DEFAULT 0,
    sgst_paise INTEGER NOT NULL DEFAULT 0,
    igst_paise INTEGER NOT NULL DEFAULT 0,
    line_total_paise INTEGER NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS receipts (
    id TEXT PRIMARY KEY,
    receipt_number TEXT NOT NULL UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    financial_year TEXT NOT NULL,
    receipt_date TEXT NOT NULL,
    receipt_type TEXT NOT NULL CHECK (receipt_type IN ('advance', 'invoice_payment')),
    invoice_id TEXT REFERENCES invoices(id),
    payment_mode TEXT NOT NULL,
    reference_no TEXT NOT NULL DEFAULT '',
    amount_paise INTEGER NOT NULL CHECK (amount_paise > 0),
    unallocated_paise INTEGER NOT NULL DEFAULT 0 CHECK (unallocated_paise >= 0),
    refunded_paise INTEGER NOT NULL DEFAULT 0 CHECK (refunded_paise >= 0),
    notes TEXT NOT NULL DEFAULT '',
    received_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS advance_allocations (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    receipt_id TEXT NOT NULL REFERENCES receipts(id),
    invoice_id TEXT NOT NULL REFERENCES invoices(id),
    amount_paise INTEGER NOT NULL CHECK (amount_paise > 0),
    allocated_by TEXT NOT NULL REFERENCES users(id),
    allocated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS credit_notes (
    id TEXT PRIMARY KEY,
    credit_note_number TEXT NOT NULL UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    invoice_id TEXT NOT NULL REFERENCES invoices(id),
    financial_year TEXT NOT NULL,
    note_date TEXT NOT NULL,
    reason TEXT NOT NULL,
    amount_paise INTEGER NOT NULL CHECK (amount_paise > 0),
    tax_reversal_paise INTEGER NOT NULL DEFAULT 0,
    approved_by TEXT REFERENCES users(id),
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS refunds (
    id TEXT PRIMARY KEY,
    refund_number TEXT NOT NULL UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    receipt_id TEXT NOT NULL REFERENCES receipts(id),
    financial_year TEXT NOT NULL,
    refund_date TEXT NOT NULL,
    payment_mode TEXT NOT NULL,
    reference_no TEXT NOT NULL DEFAULT '',
    amount_paise INTEGER NOT NULL CHECK (amount_paise > 0),
    reason TEXT NOT NULL,
    approved_by TEXT REFERENCES users(id),
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS daily_closings (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    closing_date TEXT NOT NULL,
    cash_collected_paise INTEGER NOT NULL,
    upi_collected_paise INTEGER NOT NULL,
    card_collected_paise INTEGER NOT NULL,
    other_collected_paise INTEGER NOT NULL,
    refunds_paise INTEGER NOT NULL,
    net_collected_paise INTEGER NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    closed_by TEXT NOT NULL REFERENCES users(id),
    closed_at TEXT NOT NULL,
    UNIQUE(branch_id, closing_date)
);

-- =====================================================================
-- 10. Paid Add-on Modules Tables
-- =====================================================================

-- 10A. Dental Laboratory
CREATE TABLE IF NOT EXISTS lab_cases (
    id TEXT PRIMARY KEY,
    case_number TEXT NOT NULL UNIQUE,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    plan_id TEXT REFERENCES treatment_plans(id),
    plan_item_id TEXT REFERENCES treatment_plan_items(id),
    lab_id TEXT NOT NULL REFERENCES laboratories(id),
    dentist_id TEXT NOT NULL REFERENCES users(id),
    linked_appointment_id TEXT REFERENCES appointments(id),
    tooth_fdi TEXT NOT NULL,
    prosthesis_type TEXT NOT NULL,
    material TEXT NOT NULL,
    shade TEXT NOT NULL DEFAULT '',
    instructions TEXT NOT NULL DEFAULT '',
    dispatch_date TEXT,
    due_date TEXT NOT NULL,
    trial_date TEXT,
    received_date TEXT,
    remake_count INTEGER NOT NULL DEFAULT 0,
    remake_reason TEXT NOT NULL DEFAULT '',
    lab_bill_paise INTEGER NOT NULL DEFAULT 0 CHECK (lab_bill_paise >= 0),
    lab_bill_number TEXT NOT NULL DEFAULT '',
    patient_fee_paise INTEGER NOT NULL DEFAULT 0 CHECK (patient_fee_paise >= 0),
    status TEXT NOT NULL DEFAULT 'ordered' CHECK (status IN ('ordered', 'dispatched', 'in_progress', 'trial_sent', 'remake', 'received', 'delivered', 'cancelled')),
    version INTEGER NOT NULL DEFAULT 1,
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 10B. Recall & Lead Management
CREATE TABLE IF NOT EXISTS recalls (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    recall_type TEXT NOT NULL CHECK (recall_type IN ('hygiene', 'post_op', 'crown_review', 'ortho_review', 'plan_follow_up', 'annual_check')),
    due_date TEXT NOT NULL,
    channel TEXT NOT NULL DEFAULT 'sms_demo' CHECK (channel IN ('sms_demo', 'call', 'whatsapp_demo', 'email_demo')),
    consented INTEGER NOT NULL DEFAULT 0 CHECK (consented IN (0, 1)),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'queued_preview', 'completed', 'opted_out', 'booked', 'cancelled')),
    outcome_note TEXT NOT NULL DEFAULT '',
    preview_message TEXT NOT NULL DEFAULT '',
    linked_appointment_id TEXT REFERENCES appointments(id),
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- 10C. Periodontal Charting
CREATE TABLE IF NOT EXISTS perio_charts (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    appointment_id TEXT REFERENCES appointments(id),
    chart_date TEXT NOT NULL,
    examiner_id TEXT NOT NULL REFERENCES users(id),
    unit TEXT NOT NULL DEFAULT 'mm' CHECK (unit = 'mm'),
    notes TEXT NOT NULL DEFAULT '',
    entries_json TEXT NOT NULL, -- per-tooth 6-site probing depth, recession, BOP, mobility (nullable for missing)
    created_at TEXT NOT NULL
);

-- 10D. Orthodontic Tracking
CREATE TABLE IF NOT EXISTS ortho_cases (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT NOT NULL REFERENCES patients(id),
    plan_id TEXT REFERENCES treatment_plans(id),
    dentist_id TEXT NOT NULL REFERENCES users(id),
    appliance_type TEXT NOT NULL, -- e.g. 'Clear Aligners', 'Metal Self-Ligating'
    total_stages INTEGER NOT NULL CHECK (total_stages >= 1),
    current_stage INTEGER NOT NULL DEFAULT 1,
    start_date TEXT NOT NULL,
    expected_end_date TEXT,
    missed_visits_count INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'retention', 'completed', 'paused', 'cancelled')),
    installment_schedule_json TEXT NOT NULL DEFAULT '[]',
    notes TEXT NOT NULL DEFAULT '',
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ortho_stages (
    id TEXT PRIMARY KEY,
    case_id TEXT NOT NULL REFERENCES ortho_cases(id),
    stage_number INTEGER NOT NULL,
    stage_label TEXT NOT NULL,
    planned_date TEXT,
    completed_date TEXT,
    appointment_id TEXT REFERENCES appointments(id),
    photo_document_id TEXT REFERENCES documents(id),
    status TEXT NOT NULL DEFAULT 'planned' CHECK (status IN ('planned', 'active', 'completed', 'missed')),
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(case_id, stage_number)
);

-- 10E. Consumables & Sterilization
CREATE TABLE IF NOT EXISTS consumables (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    category TEXT NOT NULL,
    unit TEXT NOT NULL,
    reorder_level_milli INTEGER NOT NULL DEFAULT 0,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL,
    UNIQUE(branch_id, code)
);

CREATE TABLE IF NOT EXISTS consumable_batches (
    id TEXT PRIMARY KEY,
    consumable_id TEXT NOT NULL REFERENCES consumables(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    batch_number TEXT NOT NULL,
    expiry_date TEXT NOT NULL,
    received_qty_milli INTEGER NOT NULL CHECK (received_qty_milli > 0),
    remaining_qty_milli INTEGER NOT NULL CHECK (remaining_qty_milli >= 0),
    unit_cost_paise INTEGER NOT NULL DEFAULT 0,
    received_date TEXT NOT NULL,
    received_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS consumable_usage (
    id TEXT PRIMARY KEY,
    batch_id TEXT NOT NULL REFERENCES consumable_batches(id),
    branch_id TEXT NOT NULL REFERENCES branches(id),
    appointment_id TEXT REFERENCES appointments(id),
    patient_id TEXT REFERENCES patients(id),
    qty_used_milli INTEGER NOT NULL CHECK (qty_used_milli > 0),
    notes TEXT NOT NULL DEFAULT '',
    used_by TEXT NOT NULL REFERENCES users(id),
    used_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS instrument_sets (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    UNIQUE(branch_id, code)
);

CREATE TABLE IF NOT EXISTS sterilization_cycles (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    cycle_number TEXT NOT NULL UNIQUE,
    autoclave_name TEXT NOT NULL,
    instrument_set_id TEXT NOT NULL REFERENCES instrument_sets(id),
    cycle_date TEXT NOT NULL,
    temperature_c INTEGER NOT NULL,
    pressure_kpa INTEGER NOT NULL,
    duration_minutes INTEGER NOT NULL,
    bi_indicator_result TEXT NOT NULL CHECK (bi_indicator_result IN ('pass', 'fail', 'pending')),
    ci_indicator_result TEXT NOT NULL CHECK (ci_indicator_result IN ('pass', 'fail', 'pending')),
    release_status TEXT NOT NULL DEFAULT 'held' CHECK (release_status IN ('released', 'blocked_failed', 'held')),
    linked_appointment_id TEXT REFERENCES appointments(id),
    notes TEXT NOT NULL DEFAULT '',
    operator_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
);

-- =====================================================================
-- 11. Licensing, Module Catalogue State & Change Requests
-- =====================================================================

CREATE TABLE IF NOT EXISTS license_manifests (
    id TEXT PRIMARY KEY,
    installation_id TEXT NOT NULL,
    product TEXT NOT NULL,
    revision INTEGER NOT NULL UNIQUE,
    module_keys_json TEXT NOT NULL,
    issued_to TEXT NOT NULL,
    issued_at TEXT NOT NULL,
    expires_at TEXT,
    key_id TEXT NOT NULL,
    is_demo_key INTEGER NOT NULL DEFAULT 0 CHECK (is_demo_key IN (0, 1)),
    raw_manifest_json TEXT NOT NULL,
    signature_b64 TEXT NOT NULL,
    imported_by TEXT REFERENCES users(id),
    imported_at TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

CREATE TABLE IF NOT EXISTS change_requests (
    id TEXT PRIMARY KEY,
    cr_number TEXT NOT NULL UNIQUE,
    client_name TEXT NOT NULL,
    requester_id TEXT NOT NULL REFERENCES users(id),
    request_kind TEXT NOT NULL CHECK (request_kind IN ('module_addon', 'bundle_upgrade', 'custom_feature')),
    module_key TEXT,
    title TEXT NOT NULL,
    business_reason TEXT NOT NULL,
    acceptance_criteria TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'submitted' CHECK (status IN (
        'submitted', 'in_review', 'quoted', 'approved', 'rejected', 'provisioning', 'activated', 'delivered'
    )),
    quote_items_json TEXT NOT NULL DEFAULT '[]',
    quote_one_time_paise INTEGER NOT NULL DEFAULT 0,
    quote_recurring_paise INTEGER NOT NULL DEFAULT 0,
    quote_notes TEXT NOT NULL DEFAULT '',
    approved_by TEXT REFERENCES users(id),
    approved_at TEXT,
    provisioned_license_revision INTEGER,
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS change_request_events (
    id TEXT PRIMARY KEY,
    cr_id TEXT NOT NULL REFERENCES change_requests(id),
    action TEXT NOT NULL,
    from_status TEXT,
    to_status TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    actor_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
);

-- =====================================================================
-- 12. Idempotency, Append-Only Audit Trail, Security Denials & Backups
-- =====================================================================

CREATE TABLE IF NOT EXISTS idempotency_keys (
    idempotency_key TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    endpoint TEXT NOT NULL,
    payload_hash TEXT NOT NULL,
    status_code INTEGER NOT NULL,
    response_json TEXT NOT NULL,
    entity_id TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_events (
    id TEXT PRIMARY KEY,
    seq INTEGER,
    actor_id TEXT,
    actor_name TEXT NOT NULL DEFAULT 'system',
    actor_role TEXT NOT NULL DEFAULT 'system',
    branch_id TEXT,
    session_ref TEXT NOT NULL DEFAULT '',
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    linked_ids_json TEXT NOT NULL DEFAULT '[]',
    action TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    redacted_diff_json TEXT NOT NULL DEFAULT '{}',
    correlation_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TRIGGER IF NOT EXISTS trg_audit_no_update
BEFORE UPDATE ON audit_events
BEGIN
    SELECT RAISE(ABORT, 'audit_events is append-only');
END;

CREATE TRIGGER IF NOT EXISTS trg_audit_no_delete
BEFORE DELETE ON audit_events
BEGIN
    SELECT RAISE(ABORT, 'audit_events is append-only');
END;

CREATE TABLE IF NOT EXISTS security_denials (
    id TEXT PRIMARY KEY,
    actor_id TEXT,
    actor_role TEXT NOT NULL DEFAULT 'anonymous',
    branch_id TEXT,
    endpoint TEXT NOT NULL,
    error_code TEXT NOT NULL,
    safe_reason TEXT NOT NULL,
    correlation_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backup_records (
    id TEXT PRIMARY KEY,
    filename TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    sha256_hash TEXT NOT NULL,
    schema_version INTEGER NOT NULL,
    reconciliation_json TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('created', 'verified', 'restored', 'failed')),
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL
);

-- =====================================================================
-- 13. Indexes Matching Real Queries
-- =====================================================================

CREATE INDEX IF NOT EXISTS idx_appointments_branch_date ON appointments(branch_id, appt_date, start_time);
CREATE INDEX IF NOT EXISTS idx_appointments_dentist_date ON appointments(dentist_id, appt_date, start_time);
CREATE INDEX IF NOT EXISTS idx_appointments_chair_date ON appointments(chair_id, appt_date, start_time);
CREATE INDEX IF NOT EXISTS idx_appointments_patient ON appointments(patient_id, appt_date DESC);
CREATE INDEX IF NOT EXISTS idx_patients_phone ON patients(phone);
CREATE INDEX IF NOT EXISTS idx_patients_name ON patients(full_name);
CREATE INDEX IF NOT EXISTS idx_tooth_findings_patient ON tooth_findings(patient_id, tooth_fdi, recorded_date DESC);
CREATE INDEX IF NOT EXISTS idx_clinical_notes_patient ON clinical_notes(patient_id, visit_date DESC);
CREATE INDEX IF NOT EXISTS idx_plans_patient ON treatment_plans(patient_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_invoices_patient ON invoices(patient_id, invoice_date DESC);
CREATE INDEX IF NOT EXISTS idx_invoices_branch_date ON invoices(branch_id, invoice_date DESC);
CREATE INDEX IF NOT EXISTS idx_receipts_patient ON receipts(patient_id, receipt_date DESC);
CREATE INDEX IF NOT EXISTS idx_receipts_branch_date ON receipts(branch_id, receipt_date DESC);
CREATE INDEX IF NOT EXISTS idx_lab_cases_status ON lab_cases(branch_id, status, due_date);
CREATE INDEX IF NOT EXISTS idx_audit_entity ON audit_events(entity_type, entity_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_events(created_at DESC);
