use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorCatalogueEntry {
    pub code: &'static str,
    pub http_status: u16,
    pub default_message: &'static str,
    pub suggested_fix: &'static str,
    pub retryable: bool,
    pub help_role: &'static str,
}

pub fn error_catalogue() -> Vec<ErrorCatalogueEntry> {
    vec![
        ErrorCatalogueEntry {
            code: "AUTH_REQUIRED",
            http_status: 401,
            default_message: "Please sign in to continue.",
            suggested_fix: "Sign in with your staff account.",
            retryable: false,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "AUTH_INVALID_CREDENTIALS",
            http_status: 401,
            default_message: "Username or password is incorrect.",
            suggested_fix: "Check your username and password, or contact the clinic owner to reset access.",
            retryable: true,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "AUTH_LOCKED",
            http_status: 423,
            default_message: "This account or session is temporarily locked.",
            suggested_fix: "Unlock your session with your password or wait a few minutes.",
            retryable: true,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "CSRF_INVALID",
            http_status: 403,
            default_message: "Security token missing or expired.",
            suggested_fix: "Refresh the page and retry your action.",
            retryable: true,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "PERMISSION_DENIED",
            http_status: 403,
            default_message: "Your role does not have permission for this action.",
            suggested_fix: "Ask an authorized staff member to perform this action.",
            retryable: false,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "CLINICAL_ACCESS_DENIED",
            http_status: 403,
            default_message: "Clinical records and attachments are restricted to authorized clinical staff.",
            suggested_fix: "Ask a dentist or authorized clinician if you need a non-clinical summary or release.",
            retryable: false,
            help_role: "dentist",
        },
        ErrorCatalogueEntry {
            code: "SIGNING_DENIED",
            http_status: 403,
            default_message: "Only an authorized practitioner with signing rights can sign clinical records.",
            suggested_fix: "Save as a draft and ask the treating dentist to review and sign.",
            retryable: false,
            help_role: "dentist",
        },
        ErrorCatalogueEntry {
            code: "BRANCH_SCOPE_DENIED",
            http_status: 403,
            default_message: "This record belongs to another branch you are not assigned to.",
            suggested_fix: "Switch to the authorized branch or ask the clinic owner for cross-branch access.",
            retryable: false,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "MODULE_NOT_LICENSED",
            http_status: 403,
            default_message: "This module is not enabled in the current clinic bundle.",
            suggested_fix: "Existing historical records remain available in read-only reports. Contact the clinic buyer to request activation.",
            retryable: false,
            help_role: "buyer",
        },
        ErrorCatalogueEntry {
            code: "NOT_FOUND",
            http_status: 404,
            default_message: "The requested record was not found.",
            suggested_fix: "Verify the reference number or refresh your list.",
            retryable: false,
            help_role: "receptionist",
        },
        ErrorCatalogueEntry {
            code: "VALIDATION_ERROR",
            http_status: 400,
            default_message: "Please check the highlighted fields.",
            suggested_fix: "Correct the invalid or missing field and try again.",
            retryable: true,
            help_role: "receptionist",
        },
        ErrorCatalogueEntry {
            code: "APPT_CONFLICT_CHAIR",
            http_status: 409,
            default_message: "The selected chair is already booked for that time.",
            suggested_fix: "Choose one of the available free slots or another chair.",
            retryable: true,
            help_role: "receptionist",
        },
        ErrorCatalogueEntry {
            code: "APPT_CONFLICT_DENTIST",
            http_status: 409,
            default_message: "The selected dentist already has an overlapping booking.",
            suggested_fix: "Choose another time slot or available dentist.",
            retryable: true,
            help_role: "receptionist",
        },
        ErrorCatalogueEntry {
            code: "APPT_CONFLICT_PATIENT",
            http_status: 409,
            default_message: "This patient already has an overlapping appointment.",
            suggested_fix: "Choose a different time slot or reschedule the existing visit.",
            retryable: true,
            help_role: "receptionist",
        },
        ErrorCatalogueEntry {
            code: "APPT_OUTSIDE_HOURS",
            http_status: 400,
            default_message: "Selected time is outside clinic working hours.",
            suggested_fix: "Choose a slot during open clinic hours.",
            retryable: true,
            help_role: "receptionist",
        },
        ErrorCatalogueEntry {
            code: "APPT_DENTIST_ON_LEAVE",
            http_status: 409,
            default_message: "The selected dentist is marked on leave during this time.",
            suggested_fix: "Pick another dentist or another date.",
            retryable: true,
            help_role: "receptionist",
        },
        ErrorCatalogueEntry {
            code: "DUPLICATE_CODE",
            http_status: 409,
            default_message: "A record with this code already exists.",
            suggested_fix: "Open the existing record to review or update it, or use a unique code.",
            retryable: true,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "DUPLICATE_BILLING",
            http_status: 409,
            default_message: "This treatment stage has already been billed.",
            suggested_fix: "Open the existing invoice instead of creating a duplicate charge.",
            retryable: false,
            help_role: "billing",
        },
        ErrorCatalogueEntry {
            code: "STALE_VERSION",
            http_status: 409,
            default_message: "Another user updated this record while you were editing.",
            suggested_fix: "Compare the latest saved version with your draft and re-apply your changes.",
            retryable: true,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "IDEMPOTENCY_CONFLICT",
            http_status: 409,
            default_message: "This submission key was already used with different details.",
            suggested_fix: "Check posting status before retrying as a new transaction.",
            retryable: false,
            help_role: "billing",
        },
        ErrorCatalogueEntry {
            code: "SIGNED_IMMUTABLE",
            http_status: 409,
            default_message: "Signed clinical records cannot be edited or deleted.",
            suggested_fix: "Record a correction as a linked signed addendum.",
            retryable: false,
            help_role: "dentist",
        },
        ErrorCatalogueEntry {
            code: "CONSENT_REQUIRED",
            http_status: 400,
            default_message: "Valid informed consent linked to the current plan version is required.",
            suggested_fix: "Capture informed consent (and guardian authority if applicable) before proceeding.",
            retryable: true,
            help_role: "dentist",
        },
        ErrorCatalogueEntry {
            code: "STERILIZATION_BLOCKED",
            http_status: 409,
            default_message: "A failed sterilization cycle cannot be released for clinical use.",
            suggested_fix: "Quarantine the instrument set, reprocess, and record a passing cycle.",
            retryable: false,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "LICENSE_INVALID",
            http_status: 400,
            default_message: "License manifest validation failed.",
            suggested_fix: "Verify the installation ID, signature, key, and manifest revision.",
            retryable: true,
            help_role: "vendor",
        },
        ErrorCatalogueEntry {
            code: "DB_BUSY",
            http_status: 503,
            default_message: "The database is momentarily busy processing another transaction.",
            suggested_fix: "Your draft is preserved. Wait a moment and retry safely.",
            retryable: true,
            help_role: "clinic_owner",
        },
        ErrorCatalogueEntry {
            code: "TAX_CONFIG_MISSING",
            http_status: 400,
            default_message: "Tax profile is missing or requires professional review.",
            suggested_fix: "Select a configured GST/exempt tax profile in Clinic Setup before issuing.",
            retryable: true,
            help_role: "billing",
        },
        ErrorCatalogueEntry {
            code: "INTERNAL_ERROR",
            http_status: 500,
            default_message: "An unexpected server error occurred.",
            suggested_fix: "Retry in a moment or share the support reference with your administrator.",
            retryable: true,
            help_role: "clinic_owner",
        },
    ]
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiErrorBody {
    pub code: String,
    pub field: Option<String>,
    pub message: String,
    pub context: Value,
    pub suggested_fix: String,
    pub retryable: bool,
    pub help_role: String,
    pub support_ref: String,
}

#[derive(Debug, Clone)]
pub struct AppError {
    pub status: StatusCode,
    pub code: String,
    pub field: Option<String>,
    pub message: String,
    pub context: Value,
    pub suggested_fix: String,
    pub retryable: bool,
    pub help_role: String,
    pub support_ref: String,
}

impl AppError {
    pub fn new(status: StatusCode, code: &str, message: impl Into<String>) -> Self {
        let entry = error_catalogue()
            .into_iter()
            .find(|e| e.code == code);
        let (suggested_fix, retryable, help_role) = match entry {
            Some(e) => (
                e.suggested_fix.to_string(),
                e.retryable,
                e.help_role.to_string(),
            ),
            None => (
                "Check your input and try again.".to_string(),
                false,
                "clinic_owner".to_string(),
            ),
        };
        Self {
            status,
            code: code.to_string(),
            field: None,
            message: message.into(),
            context: Value::Object(serde_json::Map::new()),
            suggested_fix,
            retryable,
            help_role,
            support_ref: format!("CB-{}", &Uuid::new_v4().to_string()[..8].to_uppercase()),
        }
    }

    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }

    pub fn with_context(mut self, context: Value) -> Self {
        self.context = context;
        self
    }

    pub fn with_fix(mut self, fix: impl Into<String>) -> Self {
        self.suggested_fix = fix.into();
        self
    }

    pub fn validation(field: &str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "VALIDATION_ERROR", message).with_field(field)
    }

    pub fn not_found(entity: &str) -> Self {
        Self::new(StatusCode::NOT_FOUND, "NOT_FOUND", format!("{entity} not found."))
    }

    pub fn forbidden(code: &str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, code, message)
    }

    pub fn unauthorized(code: &str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, code, message)
    }

    pub fn conflict(code: &str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }

    pub fn internal(log_detail: &str) -> Self {
        let err = Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
            "Something went wrong while completing this request. Your data has not been partially saved.",
        );
        tracing::error!(support_ref = %err.support_ref, detail = %log_detail, "Internal server error");
        err
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let body = ApiErrorBody {
            code: self.code,
            field: self.field,
            message: self.message,
            context: self.context,
            suggested_fix: self.suggested_fix,
            retryable: self.retryable,
            help_role: self.help_role,
            support_ref: self.support_ref,
        };
        (self.status, Json(serde_json::json!({ "error": body }))).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::RowNotFound => Self::not_found("Record"),
            sqlx::Error::Database(db_err) => {
                let msg = db_err.message();
                if msg.contains("SQLITE_BUSY") || msg.contains("database is locked") {
                    Self::new(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "DB_BUSY",
                        "Database is momentarily busy. Please retry safely.",
                    )
                } else if msg.contains("Signed clinical notes are immutable")
                    || msg.contains("Signed clinical documents are immutable")
                    || msg.contains("Signed clinical notes cannot be deleted")
                {
                    Self::conflict("SIGNED_IMMUTABLE", msg)
                } else if msg.contains("UNIQUE constraint failed") {
                    Self::conflict(
                        "DUPLICATE_CODE",
                        "A record with this unique identifier already exists.",
                    )
                } else {
                    Self::internal(&format!("sqlx database error: {msg}"))
                }
            }
            _ => Self::internal(&format!("sqlx error: {err}")),
        }
    }
}

pub type ApiResult<T> = Result<T, AppError>;
