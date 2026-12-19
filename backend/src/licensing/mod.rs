//! Versioned module catalogue, entitlement enforcement, dependency checks,
//! Ed25519 offline signed license manifest verification, and Change Request pricing.

use crate::audit::{log_security_denial, SecurityDenialEntry};
use crate::auth::AuthContext;
use crate::config::AppMode;
use crate::errors::{ApiResult, AppError};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

/// Public key for the DEMO TEST signing key ONLY (never trusted in customer mode).
/// Seeded deterministically from a clearly labelled demo test string inside demo-only helper.
const DEMO_SEED_LABEL: &[u8] = b"CHAIRBOOK_DEMO_TEST_KEY_NOT_FOR_PRODUCTION_V1_000000";

pub fn demo_signing_key() -> SigningKey {
    let mut hasher = Sha256::new();
    hasher.update(DEMO_SEED_LABEL);
    let bytes: [u8; 32] = hasher.finalize().into();
    SigningKey::from_bytes(&bytes)
}

pub fn demo_public_key_b64() -> String {
    B64.encode(demo_signing_key().verifying_key().as_bytes())
}

#[derive(Debug, Clone, Serialize)]
pub struct ModuleDefinition {
    pub key: &'static str,
    pub name: &'static str,
    pub tier: &'static str, // "core" | "addon" | "extension_example"
    pub catalog_version: &'static str,
    pub summary: &'static str,
    pub dependencies: &'static [&'static str],
    pub capabilities: &'static [&'static str],
    pub routes: &'static [&'static str],
    pub reports: &'static [&'static str],
    pub demo_one_time_paise: i64,
    pub demo_monthly_paise: i64,
    pub is_core: bool,
}

pub fn module_catalogue() -> Vec<ModuleDefinition> {
    vec![
        ModuleDefinition {
            key: "core",
            name: "Chairbook Core Clinic",
            tier: "core",
            catalog_version: "1.0.0",
            summary: "Setup, enquiries, registration, appointments, FDI odontogram, treatment plans, consent, signing, GST billing, reports, backups and audit.",
            dependencies: &[],
            capabilities: &["setup", "patients", "appointments", "odontogram", "treatment_plans", "consents", "signing", "billing", "reports", "backups", "audit"],
            routes: &["/schedule", "/patients", "/chairside", "/billing", "/reports", "/setup", "/admin", "/waiting-display"],
            reports: &["daily_schedule", "waiting_time", "cancellations", "follow_ups", "utilization", "treatment_status", "unbilled_work", "invoiced_procedures", "deposits", "collections", "concessions", "refunds", "receivable_ageing"],
            demo_one_time_paise: 15_000_00,
            demo_monthly_paise: 1_999_00,
            is_core: true,
        },
        ModuleDefinition {
            key: "laboratory",
            name: "Dental Laboratory",
            tier: "addon",
            catalog_version: "1.0.0",
            summary: "Linked crown/bridge/denture lab cases, shades, dispatch, trials, remakes, lab bills, case margin and overdue flags.",
            dependencies: &["core"],
            capabilities: &["lab_cases", "lab_bills", "case_margin", "overdue_alerts"],
            routes: &["/lab"],
            reports: &["lab_pending", "lab_margin"],
            demo_one_time_paise: 5_000_00,
            demo_monthly_paise: 499_00,
            is_core: false,
        },
        ModuleDefinition {
            key: "recall_crm",
            name: "Recall & Lead Management",
            tier: "addon",
            catalog_version: "1.0.0",
            summary: "Consented reminders, overdue recalls, non-conversion tracking, call queue and local demo message previews.",
            dependencies: &["core"],
            capabilities: &["recalls", "reminder_previews", "lead_pipeline", "opt_out"],
            routes: &["/recalls"],
            reports: &["recall_due", "enquiry_conversion"],
            demo_one_time_paise: 4_500_00,
            demo_monthly_paise: 449_00,
            is_core: false,
        },
        ModuleDefinition {
            key: "perio_charting",
            name: "Periodontal Charting",
            tier: "addon",
            catalog_version: "1.0.0",
            summary: "Clinician-entered six-site probing depth, recession, BOP and mobility charts with dated comparisons and printout.",
            dependencies: &["core"],
            capabilities: &["six_site_chart", "dated_comparison", "perio_print"],
            routes: &["/chairside?tab=perio"],
            reports: &["perio_activity"],
            demo_one_time_paise: 4_000_00,
            demo_monthly_paise: 399_00,
            is_core: false,
        },
        ModuleDefinition {
            key: "orthodontics",
            name: "Orthodontic Tracking",
            tier: "addon",
            catalog_version: "1.0.0",
            summary: "Linked appliance/aligner cases, stages, progress photos, review visits, missed visits and installment schedule.",
            dependencies: &["core"],
            capabilities: &["ortho_cases", "aligner_stages", "installment_schedule"],
            routes: &["/chairside?tab=ortho"],
            reports: &["ortho_active"],
            demo_one_time_paise: 5_500_00,
            demo_monthly_paise: 549_00,
            is_core: false,
        },
        ModuleDefinition {
            key: "consumables_sterilization",
            name: "Consumables & Sterilization",
            tier: "addon",
            catalog_version: "1.0.0",
            summary: "Batch-tracked stock, expiry, chairside usage, reorder levels and autoclave cycle tracking with failed-cycle release block.",
            dependencies: &["core"],
            capabilities: &["batches", "expiry_alerts", "usage_log", "sterilization_cycles"],
            routes: &["/consumables"],
            reports: &["stock_expiry", "sterilization_log"],
            demo_one_time_paise: 6_000_00,
            demo_monthly_paise: 599_00,
            is_core: false,
        },
        ModuleDefinition {
            key: "multi_clinic",
            name: "Multi-Clinic Management",
            tier: "addon",
            catalog_version: "1.0.0",
            summary: "Branch schedules, practitioner assignments, controlled cross-branch access, branch-specific fees and consolidated reports.",
            dependencies: &["core"],
            capabilities: &["multi_branch", "branch_fees", "consolidated_reports"],
            routes: &["/setup?tab=branches", "/reports?scope=all"],
            reports: &["branch_consolidated"],
            demo_one_time_paise: 9_000_00,
            demo_monthly_paise: 999_00,
            is_core: false,
        },
        ModuleDefinition {
            key: "practice_analytics",
            name: "Practice Analytics",
            tier: "addon",
            catalog_version: "1.0.0",
            summary: "Chair utilization by available minutes, plan acceptance by amount, referral conversion and provider collections with source drill-down.",
            dependencies: &["core"],
            capabilities: &["chair_minutes_util", "plan_acceptance_value", "referral_conversion", "provider_collections"],
            routes: &["/reports?tab=analytics"],
            reports: &["analytics_overview"],
            demo_one_time_paise: 5_000_00,
            demo_monthly_paise: 499_00,
            is_core: false,
        },
        ModuleDefinition {
            key: "patient_feedback",
            name: "Patient Feedback (Example Extension)",
            tier: "extension_example",
            catalog_version: "1.0.0",
            summary: "Tested reference extension module showing how new modules register capabilities, routes, permissions and reports without forking.",
            dependencies: &["core"],
            capabilities: &["feedback_capture", "feedback_summary"],
            routes: &["/feedback"],
            reports: &["feedback_summary"],
            demo_one_time_paise: 1_500_00,
            demo_monthly_paise: 149_00,
            is_core: false,
        },
    ]
}

pub fn all_module_keys() -> Vec<String> {
    module_catalogue().into_iter().map(|m| m.key.to_string()).collect()
}

pub fn validate_module_dependencies(keys: &[String]) -> Result<Vec<String>, String> {
    let cat = module_catalogue();
    let mut normalized = vec!["core".to_string()];
    for k in keys {
        let trimmed = k.trim();
        if trimmed.is_empty() {
            continue;
        }
        let def = cat
            .iter()
            .find(|m| m.key == trimmed)
            .ok_or_else(|| format!("Unknown module key '{trimmed}'."))?;
        for dep in def.dependencies {
            if *dep != "core" && !keys.iter().any(|x| x == dep) {
                return Err(format!(
                    "Module '{}' requires dependency '{}' which is not included.",
                    def.name, dep
                ));
            }
        }
        if !normalized.contains(&trimmed.to_string()) {
            normalized.push(trimmed.to_string());
        }
    }
    Ok(normalized)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicensePayload {
    pub installation_id: String,
    pub product: String,
    pub revision: i64,
    pub module_keys: Vec<String>,
    pub issued_to: String,
    pub issued_at: String,
    pub expires_at: Option<String>,
    pub key_id: String,
    pub is_demo_key: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedLicenseEnvelope {
    pub payload: LicensePayload,
    pub signature_b64: String,
}

impl LicensePayload {
    /// Canonical JSON bytes signed by Ed25519 (sorted/deterministic struct field order).
    pub fn canonical_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

pub fn sign_license_with_key(payload: &LicensePayload, signing_key: &SigningKey) -> SignedLicenseEnvelope {
    let bytes = payload.canonical_bytes();
    let sig: Signature = signing_key.sign(&bytes);
    SignedLicenseEnvelope {
        payload: payload.clone(),
        signature_b64: B64.encode(sig.to_bytes()),
    }
}

pub fn verify_license_envelope(
    envelope: &SignedLicenseEnvelope,
    expected_installation_id: &str,
    current_max_revision: i64,
    mode: AppMode,
    vendor_public_key_b64: Option<&str>,
    today_iso: &str,
) -> Result<(), String> {
    let p = &envelope.payload;
    if p.product != "chairbook" {
        return Err(format!("Wrong product '{}'; expected 'chairbook'.", p.product));
    }
    if p.installation_id != expected_installation_id {
        return Err(format!(
            "License is bound to installation '{}', but this installation is '{}'.",
            p.installation_id, expected_installation_id
        ));
    }
    if p.revision <= current_max_revision {
        return Err(format!(
            "License revision rollback rejected: manifest revision {} must be greater than current revision {}.",
            p.revision, current_max_revision
        ));
    }
    if let Some(ref exp) = p.expires_at {
        let exp_date = &exp[..exp.len().min(10)];
        if exp_date < today_iso {
            return Err(format!("License expired on {exp_date}."));
        }
    }
    if p.is_demo_key && !mode.is_demo() {
        return Err("Demo test license keys are strictly rejected in customer installations.".to_string());
    }

    let pub_key_bytes: [u8; 32] = if p.is_demo_key {
        demo_signing_key().verifying_key().to_bytes()
    } else if let Some(b64) = vendor_public_key_b64 {
        let raw = B64.decode(b64.trim()).map_err(|_| "Invalid configured vendor public key encoding.".to_string())?;
        raw.try_into().map_err(|_| "Invalid configured vendor public key length.".to_string())?
    } else {
        return Err("No production vendor public key is configured on this installation.".to_string());
    };

    let vk = VerifyingKey::from_bytes(&pub_key_bytes)
        .map_err(|_| "Malformed Ed25519 verifying key.".to_string())?;
    let sig_raw = B64
        .decode(envelope.signature_b64.trim())
        .map_err(|_| "Malformed base64 signature.".to_string())?;
    let sig_bytes: [u8; 64] = sig_raw
        .try_into()
        .map_err(|_| "Invalid Ed25519 signature length.".to_string())?;
    let sig = Signature::from_bytes(&sig_bytes);

    vk.verify(&p.canonical_bytes(), &sig)
        .map_err(|_| "Ed25519 cryptographic signature verification failed.".to_string())?;

    validate_module_dependencies(&p.module_keys)?;
    Ok(())
}

/// Returns active entitled module keys for the installation.
/// In demo mode, respects presenter_bundle_override if set (never in customer mode!).
pub async fn get_enabled_modules(pool: &SqlitePool, mode: AppMode) -> ApiResult<(Vec<String>, String)> {
    let override_opt: Option<Option<String>> = sqlx::query_scalar(
        "SELECT presenter_bundle_override FROM installation_meta WHERE id = 1",
    )
    .fetch_optional(pool)
    .await?;

    if mode.is_demo() {
        if let Some(Some(json_str)) = override_opt {
            if !json_str.trim().is_empty() {
                if let Ok(list) = serde_json::from_str::<Vec<String>>(&json_str) {
                    return Ok((list, "presenter_preview".to_string()));
                }
            }
        }
    }

    let latest_license: Option<String> = sqlx::query_scalar(
        "SELECT module_keys_json FROM license_manifests WHERE active = 1 ORDER BY revision DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;

    if let Some(json_str) = latest_license {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(&json_str) {
            return Ok((list, "license".to_string()));
        }
    }

    Ok((vec!["core".to_string()], "default_core".to_string()))
}

pub async fn require_module_enabled(
    pool: &SqlitePool,
    mode: AppMode,
    auth: &AuthContext,
    module_key: &str,
    endpoint: &str,
) -> ApiResult<()> {
    let (enabled, _source) = get_enabled_modules(pool, mode).await?;
    if enabled.iter().any(|k| k == module_key) {
        return Ok(());
    }
    log_security_denial(
        pool,
        SecurityDenialEntry {
            actor_id: Some(auth.user_id.clone()),
            actor_role: auth.role.clone(),
            branch_id: Some(auth.active_branch_id.clone()),
            endpoint: endpoint.to_string(),
            error_code: "MODULE_NOT_LICENSED".to_string(),
            safe_reason: format!("Module '{module_key}' not enabled in current bundle"),
            correlation_id: auth.correlation_id.clone(),
        },
    )
    .await;
    Err(AppError::forbidden(
        "MODULE_NOT_LICENSED",
        format!(
            "The '{module_key}' module is not enabled in the current package. Existing historical records remain accessible in read-only reports. Ask the clinic buyer to request activation."
        ),
    ))
}
