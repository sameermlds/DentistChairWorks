# Chairbook — Indian Dental Clinic CRM & Mini EMR

A standalone, offline-ready sales demonstrator built for independent dentists and small multi-chair dental practices in India.

- **Backend:** Rust stable (`1.100+`), Axum `0.7`, Tokio, SQLx `0.8`, real SQLite (WAL mode, foreign keys enforced on every connection)
- **Frontend:** React `18`, TypeScript strict mode, Vite `6`, local bundled `Inter` fonts (`@fontsource/inter`), local `lucide-react` icons
- **Deployment:** Single Rust binary serves both the production React build and `/api/v1`. No hosted database, compulsory internet connection, paid API, or Docker required.

## Quick Start (One Command)

**macOS / Linux:**
```bash
chmod +x ./start-demo.sh && ./start-demo.sh
```

**Windows PowerShell:**
```powershell
.\start-demo.ps1
```

Then open **http://127.0.0.1:8080**.

To reset the fictional demo database cleanly:
```bash
./target/release/chairbook-server --mode demo --reset-demo --data-dir ./data --frontend-dist ./frontend/dist
```

## Fictional Demo Logins (Password: `Chairbook@2026`)
| Username | Role | Access Highlights |
|---|---|---|
| `reception` | Receptionist | Chair schedule, booking, waitlist, waiting display, patient registration (NO clinical notes/attachments) |
| `dentist` | Dentist (`Dr. Meera Deshmukh`) | Chairside FDI odontogram, findings, plans, consent, notes & signing, addenda, perio, ortho, lab |
| `dentist2` | Dentist (`Dr. Rohan Kulkarni`) | Assigned to **Naupada Main Clinic only** (demonstrates cross-branch isolation) |
| `assistant` | Assistant (`Sneha Sawant`) | Clinical read, consumables/sterilization, cannot sign clinical notes |
| `billing` | Billing Desk (`Nitin Bhosale`) | Invoices, advances, receipts, advance allocation, daily closing (minimal charge info only) |
| `owner` | Clinic Owner | Full clinic control, reports, backups, presenter preview switch |
| `admin` | Admin Only | Setup & audit only — **no clinical record access or signing rights** |
| `auditor` | Auditor | Read-only audit trail, security denials, and reports |
| `buyer` | Clinic Buyer | Module catalogue, bundle comparison, Change Requests, license import |
| `vendor` | Vendor Desk (Demo) | Demo Ed25519 manifest signing & CR quoting |

## Module-by-Module Status

| Module | Key | Implemented Screens | Key API Endpoints | Verified Status |
|---|---|---|---|---|
| Core Setup & Masters | `core` | `SetupPage` (Procedures, CSV Import, Clinic, Staff/RBAC, Tax Profiles) | `/setup/clinic`, `/setup/overview`, `/setup/procedures`, `/setup/procedures/import-csv` | Tested (duplicate guard + atomic CSV rollback) |
| Enquiries & Registration | `core` | `PatientsPage` (Search, Register, Shared-phone Family, Enquiries Convert) | `/patients`, `/patients/duplicates`, `/patients/merge`, `/enquiries/:id/convert` | Tested (siblings sharing phone kept distinct) |
| Appointments & Waiting | `core` | `SchedulePage`, `WaitingDisplayPage` | `/appointments/schedule`, `/appointments`, `/appointments/:id/move`, `/appointments/waiting-display` | Tested (overlap msg + free alternatives + privacy-safe display) |
| Clinical Records & FDI Chart | `core` | `ChairsidePage`, `Odontogram` (SVG permanent/primary/mixed + textual) | `/clinical/patients/:id/chart`, `/findings`, `/notes`, `/notes/:id/addendum` | Tested (immutable signed notes + addendum + RBAC denial) |
| Treatment Plans & Consent | `core` | `ChairsidePage` (Plans tab + Consent modal) | `/treatment/patients/:id/plans`, `/items/:id/decide`, `/plans/:id/consent`, `/bump-version` | Tested (estimate ≠ revenue + exact-version consent) |
| Protected Docs & Rx | `core` | `ChairsidePage` (Files & Rx tab) | `/documents/patients/:id`, `/upload`, `/clinical-doc`, `/documents/:id/download` | Tested (auth & hash verified; reception denied) |
| GST Billing & Receipts | `core` | `BillingPage` + Letterhead Print | `/billing/overview`, `/invoices`, `/receipts`, `/advances/allocate`, `/credit-notes`, `/daily-closing` | Tested (exact paise + idempotency + duplicate-billing guard) |
| Reports & Trace | `core` | `ReportsPage`, `TraceModal` | `/reports`, `/trace/:type/:id` | Tested (field-level privacy + formula-safe CSV) |
| Dental Laboratory | `laboratory` | `LabPage` | `/lab/cases` | Tested (overdue flag + Core-only entitlement gate) |
| Recall & Lead Management | `recall_crm` | `RecallPage` | `/recalls` | Implemented (local preview + opt-out suppression) |
| Periodontal Charting | `perio_charting` | `ChairsidePage` (Perio tab) | `/perio/patients/:id` | Implemented (6-site mm validation, no auto diagnosis) |
| Orthodontic Tracking | `orthodontics` | `ChairsidePage` (Ortho tab) | `/ortho/patients/:id` | Implemented (aligner stages & installment schedule) |
| Consumables & Sterilization | `consumables_sterilization` | `ConsumablesPage` | `/consumables`, `/consumables/usage`, `/consumables/cycles/:id/release` | Tested (failed BI/CI cycle release blocked) |
| Multi-Clinic Management | `multi_clinic` | Branch switcher, consolidated reports | `/auth/switch-branch`, `/setup/branches`, `/reports?scope=all` | Tested (cross-branch isolation) |
| Practice Analytics | `practice_analytics` | `ReportsPage` (Analytics view) | `/reports?report=analytics_overview` | Implemented (live SQL calculations) |
| Example Extension Module | `patient_feedback` | `FeedbackPage` | `/feedback` | Implemented (registered without forking) |
| Licensing, CRs & Backups | `core` | `ModulesPage`, `AdminPage` | `/modules/*`, `/admin/audit`, `/admin/backups`, `/sync/changes`, `/openapi.json` | Tested (Ed25519 verify, rollback block, AES-256-GCM backup) |

## Additional Documentation
- [Timed 5-Minute Sales Walkthrough](docs/SALES_WALKTHROUGH.md)
- [Offline Ed25519 License Exercise](docs/LICENSE_EXERCISE.md)
- [Backup & Recovery Guide](docs/BACKUP_AND_RECOVERY.md)
- [Secure Multi-Counter LAN Setup](docs/LAN_SETUP.md)
- [Go-Live Regulatory Checklist (India)](docs/GO_LIVE_CHECKLIST.md)
- [ER Diagram](docs/ER_DIAGRAM.md)
- [PostgreSQL Migration Guide](docs/POSTGRES_MIGRATION.md)

## Known Scope Notes / Production Prerequisites
- Demo data is entirely fictional for **Thane Smiles Dental Care**; replace all identifiers, tax profiles, and stationery before live use.
- External SMS/WhatsApp delivery, live payment gateway settlement, and statutory GST filing are intentionally offline/simulated previews.
- In-app clinical note signing is an attestation, not a certified IT Act DSC.
- Android app is planned (documented OpenAPI 3.1 + Bearer auth + scoped `/api/v1/sync/changes` feed) and not built in this release.
