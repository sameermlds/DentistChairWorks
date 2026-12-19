pub mod addons;
pub mod admin;
pub mod appointments;
pub mod auth;
pub mod billing;
pub mod clinical;
pub mod documents;
pub mod modules;
pub mod patients;
pub mod reports;
pub mod setup;
pub mod treatment;

use crate::state::AppState;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::Router;
use std::path::PathBuf;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

pub fn build_router(state: AppState) -> Router {
    let dist_dir: PathBuf = state.config.frontend_dist_dir.clone();
    let index_file = dist_dir.join("index.html");

    let api = Router::new()
        // Health, Meta & OpenAPI
        .route("/health", get(admin::health))
        .route("/meta/errors", get(admin::get_error_catalogue))
        .route("/openapi.json", get(admin::openapi_json))
        // Auth & Sessions
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/auth/switch-branch", post(auth::switch_branch))
        .route("/auth/lock", post(auth::lock_session))
        .route("/auth/unlock", post(auth::unlock_session))
        .route("/auth/sessions", get(auth::list_sessions))
        .route("/auth/sessions/:id/revoke", post(auth::revoke_session))
        // Clinic Setup & Master Data
        .route("/setup/clinic", get(setup::get_clinic_profile).put(setup::update_clinic_profile))
        .route("/setup/overview", get(setup::get_setup_overview))
        .route("/setup/procedures", post(setup::create_procedure))
        .route("/setup/procedures/csv-template", get(setup::csv_template))
        .route("/setup/procedures/import-csv", post(setup::import_procedures_csv))
        .route("/setup/procedures/:id", patch(setup::set_procedure_active))
        .route("/setup/branch-fees", post(setup::set_branch_fee))
        .route("/setup/leave", post(setup::create_leave))
        .route("/setup/labs", post(setup::create_lab))
        .route("/setup/users", post(setup::create_user))
        .route("/setup/chairs", post(setup::create_chair))
        .route("/setup/branches", post(setup::create_branch))
        // Patients, Enquiries, Merges & Privacy
        .route("/patients", get(patients::list_patients).post(patients::create_patient))
        .route("/patients/duplicates", get(patients::find_duplicates))
        .route("/patients/merge", post(patients::merge_patients))
        .route("/patients/:id", get(patients::get_patient))
        .route("/patients/:id/family", post(patients::link_family))
        .route("/patients/:id/privacy-requests", post(patients::create_privacy_request))
        .route("/enquiries", get(patients::list_enquiries).post(patients::create_enquiry))
        .route("/enquiries/:id/convert", post(patients::convert_enquiry))
        // Appointments, Waitlist & Waiting Display
        .route("/appointments/schedule", get(appointments::get_schedule))
        .route("/appointments/waiting-display", get(appointments::waiting_display))
        .route("/appointments", post(appointments::create_appointment))
        .route("/appointments/:id/move", patch(appointments::move_appointment))
        .route("/appointments/:id/status", patch(appointments::transition_status))
        .route("/waitlist", post(appointments::add_waitlist))
        // Clinical Records, Odontogram & Signing
        .route("/clinical/patients/:id/chart", get(clinical::get_clinical_chart))
        .route("/clinical/patients/:id/medical-history", put(clinical::update_medical_history))
        .route("/clinical/patients/:id/findings", post(clinical::create_tooth_finding))
        .route("/clinical/patients/:id/notes", post(clinical::create_clinical_note))
        .route("/clinical/notes/:id", put(clinical::update_clinical_note))
        .route("/clinical/notes/:id/sign", post(clinical::sign_clinical_note))
        .route("/clinical/notes/:id/addendum", post(clinical::add_signed_addendum))
        // Versioned Treatment Plans & Consent
        .route("/treatment/patients/:id/plans", get(treatment::list_patient_plans).post(treatment::create_plan))
        .route("/treatment/items/:id/decide", post(treatment::decide_plan_item))
        .route("/treatment/plans/:id/consent", post(treatment::record_plan_consent))
        .route("/treatment/plans/:id/bump-version", post(treatment::bump_plan_version))
        // Protected Documents & Clinical Letters/Rx
        .route("/documents/patients/:id", get(documents::list_patient_documents))
        .route("/documents/patients/:id/upload", post(documents::upload_attachment))
        .route("/documents/patients/:id/clinical-doc", post(documents::create_clinical_doc))
        .route("/documents/clinical/:id/sign", post(documents::sign_clinical_doc))
        .route("/documents/:id/download", get(documents::download_attachment))
        // Billing & Receipts
        .route("/billing/overview", get(billing::get_billing_overview))
        .route("/billing/invoices", post(billing::create_invoice))
        .route("/billing/invoices/:id", get(billing::get_invoice_detail))
        .route("/billing/receipts", post(billing::record_receipt))
        .route("/billing/advances/allocate", post(billing::allocate_advance))
        .route("/billing/credit-notes", post(billing::create_credit_note))
        .route("/billing/daily-closing", post(billing::close_day))
        // Reports & Bidirectional Trace
        .route("/reports", get(reports::run_report))
        .route("/trace/:entity_type/:entity_id", get(reports::trace_entity))
        // Modules, Presenter Switch, Change Requests & Offline Licensing
        .route("/modules/overview", get(modules::get_modules_overview))
        .route("/modules/presenter-switch", post(modules::presenter_switch))
        .route("/modules/change-requests", post(modules::create_change_request))
        .route("/modules/change-requests/:id/transition", post(modules::update_cr_status))
        .route("/modules/license/demo-sign", post(modules::generate_demo_license))
        .route("/modules/license/import", post(modules::import_license))
        // Paid Add-on Modules + Extension Example
        .route("/lab/cases", get(addons::list_lab_cases).post(addons::create_lab_case))
        .route("/lab/cases/:id", patch(addons::update_lab_case))
        .route("/recalls", get(addons::list_recalls).post(addons::create_recall))
        .route("/perio/patients/:id", get(addons::list_perio_charts).post(addons::create_perio_chart))
        .route("/ortho/patients/:id", get(addons::list_ortho_cases).post(addons::create_ortho_case))
        .route("/consumables", get(addons::get_consumables_overview))
        .route("/consumables/usage", post(addons::record_consumable_usage))
        .route("/consumables/cycles/:id/release", post(addons::release_sterilization_cycle))
        .route("/feedback", get(addons::list_feedback).post(addons::create_feedback))
        // Audit, Backups, Exports, Mobile Sync & Demo Reset
        .route("/admin/audit", get(admin::list_audit_events))
        .route("/admin/backups", get(admin::list_backups).post(admin::create_backup))
        .route("/admin/backups/verify", post(admin::verify_backup))
        .route("/admin/backups/:filename/download", get(admin::download_backup))
        .route("/admin/export-json", get(admin::open_json_export))
        .route("/admin/reset-demo", post(admin::reset_demo_endpoint))
        .route("/sync/changes", get(admin::sync_changes));

    let mut router = Router::new().nest("/api/v1", api);

    if dist_dir.exists() && index_file.exists() {
        let serve_dir = ServeDir::new(&dist_dir).not_found_service(ServeFile::new(&index_file));
        router = router.fallback_service(serve_dir);
    } else {
        router = router.fallback(fallback_no_build);
    }

    router
        .layer(RequestBodyLimitLayer::new(15 * 1024 * 1024))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        ))
        .with_state(state)
}

async fn fallback_no_build() -> Response {
    (
        StatusCode::OK,
        Html(
            "<h1>Chairbook API is running</h1><p>Build the React frontend (<code>npm run build</code> in <code>frontend/</code>) to serve the UI from this Rust service.</p>",
        ),
    )
        .into_response()
}
