-- Chairbook Schema v2 (0002_extensions_and_sync.sql)
-- Adds tested example extension module (patient_feedback) and mobile sync change feed.

CREATE TABLE IF NOT EXISTS patient_feedback (
    id TEXT PRIMARY KEY,
    branch_id TEXT NOT NULL REFERENCES branches(id),
    patient_id TEXT REFERENCES patients(id),
    appointment_id TEXT REFERENCES appointments(id),
    rating INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 5),
    category TEXT NOT NULL DEFAULT 'general' CHECK (category IN ('general', 'wait_time', 'front_desk', 'cleanliness', 'billing')),
    comment TEXT NOT NULL DEFAULT '',
    submitted_at TEXT NOT NULL,
    recorded_by TEXT REFERENCES users(id)
);

CREATE TABLE IF NOT EXISTS sync_changes (
    cursor INTEGER PRIMARY KEY AUTOINCREMENT,
    entity_type TEXT NOT NULL, -- 'appointment', 'patient_summary', 'waitlist'
    entity_id TEXT NOT NULL,
    branch_id TEXT NOT NULL,
    op TEXT NOT NULL CHECK (op IN ('upsert', 'delete')),
    version INTEGER NOT NULL DEFAULT 1,
    sensitivity TEXT NOT NULL DEFAULT 'operational' CHECK (sensitivity IN ('operational', 'clinical', 'financial')),
    payload_json TEXT NOT NULL,
    changed_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sync_changes_branch_cursor ON sync_changes(branch_id, cursor);
CREATE INDEX IF NOT EXISTS idx_patient_feedback_branch ON patient_feedback(branch_id, submitted_at DESC);
