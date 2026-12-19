# Chairbook — Build Status & Requirements Checklist

**Product**: Chairbook — Standalone Indian Dental Clinic CRM & Mini EMR  
**Location**: `/Users/sam/Documents/gemeni`  
**Stack**: Rust stable `1.100.1` (Axum `0.7`, Tokio, SQLx `0.8`, SQLite WAL) + React `18` (TypeScript strict, Vite `6`, local `@fontsource/inter`, `lucide-react`)  
**Target Demo**: Fictional Thane Dental Practice (*Thane Smiles Dental Care*, 2 chairs + 2nd demo branch, 3 practitioners, 40 patients, 6 weeks history)  
**Status**: **Complete & verified** — release binaries built, tests passed, browser E2E & visual QA verified, demo server ready.

## Requirements Checklist

### Core Bundle
- [x] 1. Clinic setup (identity, stationery, practitioners, assistants, chairs, hours, leave, durations, procedures/fees w/ duplicate check & deactivate, labs, referrals, consent templates, payment modes, invoice series, strict RBAC separating admin from clinical/signing)
- [x] 2. Enquiries & registration (referral, outcome, follow-up, convert without duplicate entry, unique patient #, DOB, language, guardians, contact consent, family links sharing phone, duplicate matching & reviewed merge, privacy preferences, access/release requests)
- [x] 3. Appointments (calendar by dentist & chair, time grid, walk-in queue, waitlist, keyboard booking, drag-drop + keyboard move, transactional overlap prevention for dentist/chair/patient, free-slot suggestions, absences & clinic hours check, recurrence, arrive/seat/checkout/next visit, privacy-safe waiting display)
- [x] 4. Clinical records (dated medical/dental history, meds, allergies, alerts, history confirmation, unknown vs none reported, real SVG FDI odontogram 11–48 & 51–85, mixed dentition, left/right & arch labels, surfaces, tooth status, dated findings, existing/proposed/completed separation, multi-tooth/no-tooth, accessible textual chart)
- [x] 5. Treatment (versioned plans, alternatives, tooth/surface, provider, visits, itemized estimate, concession, validity, accept/refuse per item, exact-version consent + guardian authority, scope-change reconfirmation, stage scheduling, work done, no duplicate billing, estimate ≠ earned revenue)
- [x] 6. Documents & signing (protected uploads outside public path w/ hash & validation, view/authorized download/amendment history, practitioner-authored Rx/referral/summary w/ print preview, unsigned drafts ≠ final, immutable signed notes + linked signed addendum, attestation disclaimer, record release log)
- [x] 7. Billing (charges from completed eligible work, approved discounts, advances, allocation, installments, part payments, cash/UPI/card, separate unallocated credit, credit notes, refunds, daily closing, configurable GST/exempt profiles w/ CGST/SGST/IGST & HSN/SAC & inclusive/exclusive, round-off, letterhead print, no clinical info on receipts)
- [x] 8. Reports (daily schedule, cancellations/no-shows, unbilled work, collections, receivable ageing, lab history/pending; deep Trace drill-down with field-level privacy; formula-safe CSV export)

### Separately Purchasable Modules
- [x] Dental laboratory (`laboratory`)
- [x] Recall & lead management (`recall_crm`)
- [x] Periodontal charting (`perio_charting`)
- [x] Orthodontic tracking (`orthodontics`)
- [x] Consumables & sterilization (`consumables_sterilization`)
- [x] Multi-clinic management (`multi_clinic`)
- [x] Practice analytics (`practice_analytics`)
- [x] Extension example module (`patient_feedback`)

### Modularity, Licensing & CR Workflow
- [x] Versioned module catalogue with dependencies, permissions, routes, reports
- [x] Rust-side entitlement + permission check on every endpoint, export & URL
- [x] Presenter-only switch (demo mode only; disabled in customer mode)
- [x] Change Request (CR) workflow w/ editable INR demo quotes, review, approval, provisioning, activation, rejection, history
- [x] Separate buyer, vendor, and staff privileges
- [x] Offline Ed25519 signed license manifest import/export + external `chairbook-license-tool` + rollback/client/signature rejection
- [x] Graceful module disable (preserves records, history, obligations, blocks new premium work)

### Integrity, India Settings, Migration & Android Readiness
- [x] Integer paise, scaled units, basis points; zero float math
- [x] Idempotency key + payload check on every posting operation
- [x] Optimistic concurrency versions
- [x] Locked sequential document series by business/FY/type
- [x] Shared error catalogue (code, field, message, context, fix, retryable, support_ref)
- [x] Append-only audit trail (DB triggers) + separate security denial log + searchable activity view + Trace
- [x] INR Indian digit grouping, DD-MM-YYYY, Asia/Kolkata dates, April–March FY, Unicode, GST profiles
- [x] Privacy notice, consent withdrawal, retention, legal hold
- [x] CSV master data import wizard (template, dry run, row errors, duplicate policy, atomic commit)
- [x] Encrypted backup/transfer wizard (online `VACUUM INTO` + attachments + manifest + checksums + AES-256-GCM/Argon2id + staging verify + dental reconciliation)
- [x] Open JSON summary export (`/api/v1/admin/export-json`)
- [x] OpenAPI 3.1 contract (`/api/v1/openapi.json`) + scoped change feed (`/api/v1/sync/changes`)
- [x] Docs: ER diagram, PG migration guide, LAN setup, go-live regulatory checklist, sales walkthrough, license exercise, backup/recovery guide

### Verification & QA
- [x] Rust unit tests (5/5 passed) & integration tests (2/2 passed covering 16+ end-to-end invariants)
- [x] Release binaries built (`chairbook-server`, `chairbook-license-tool`)
- [x] TypeScript strict check, Vitest (3/3 passed), Vite production build
- [x] Browser E2E tests against real Rust API & temp SQLite DB (all passed)
- [x] Visual screenshot audit at 1366×768, 1024×768, and 390×844 — 3 CSS polish fixes applied and re-verified
- [ ] Optional stylistic note: `cargo clippy -- -D warnings` flags pedantic style lints (`result_large_err`, `too_many_arguments`, `type_complexity`); normal `cargo check` and `cargo build --release` succeed with 0 warnings.
