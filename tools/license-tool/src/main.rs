//! Offline Vendor License Provisioning CLI for Chairbook.
//! Kept strictly outside the customer application binary.
//! Generates Ed25519 keypairs, signs license manifests, and verifies envelopes offline.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chrono::Utc;
use clap::{Parser, Subcommand};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "chairbook-license-tool", about = "Offline Ed25519 license signing tool for Chairbook")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate a new Ed25519 vendor signing keypair
    Keygen {
        #[arg(long)]
        out_private: PathBuf,
        #[arg(long)]
        out_public: PathBuf,
    },
    /// Sign a license manifest JSON bound to an installation ID
    Sign {
        #[arg(long)]
        private_key: PathBuf,
        #[arg(long)]
        installation_id: String,
        #[arg(long)]
        issued_to: String,
        #[arg(long)]
        revision: i64,
        #[arg(long, help = "Comma-separated module keys e.g. core,laboratory,recall_crm")]
        modules: String,
        #[arg(long)]
        expires_at: Option<String>,
        #[arg(long, default_value = "vendor-key-1")]
        key_id: String,
        #[arg(long, default_value_t = false)]
        demo_key: bool,
        #[arg(long)]
        out: PathBuf,
    },
    /// Print the demo test public key (DEMO USE ONLY)
    DemoPublicKey,
    /// Verify a signed license envelope against a public key file
    Verify {
        #[arg(long)]
        public_key: PathBuf,
        #[arg(long)]
        manifest: PathBuf,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LicensePayload {
    installation_id: String,
    product: String,
    revision: i64,
    module_keys: Vec<String>,
    issued_to: String,
    issued_at: String,
    expires_at: Option<String>,
    key_id: String,
    is_demo_key: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SignedLicenseEnvelope {
    payload: LicensePayload,
    signature_b64: String,
}

fn demo_signing_key() -> SigningKey {
    let mut hasher = Sha256::new();
    hasher.update(b"CHAIRBOOK_DEMO_TEST_KEY_NOT_FOR_PRODUCTION_V1_000000");
    let bytes: [u8; 32] = hasher.finalize().into();
    SigningKey::from_bytes(&bytes)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Keygen { out_private, out_public } => {
            let sk = SigningKey::generate(&mut OsRng);
            let vk = sk.verifying_key();
            fs::write(&out_private, B64.encode(sk.to_bytes()))?;
            fs::write(&out_public, B64.encode(vk.as_bytes()))?;
            println!("Generated Ed25519 vendor keypair.");
            println!("  Private key (KEEP OFFLINE): {}", out_private.display());
            println!("  Public key (configure in customer app): {}", out_public.display());
        }
        Commands::Sign {
            private_key,
            installation_id,
            issued_to,
            revision,
            modules,
            expires_at,
            key_id,
            demo_key,
            out,
        } => {
            let sk_b64 = fs::read_to_string(&private_key)?.trim().to_string();
            let sk_bytes: [u8; 32] = B64.decode(sk_b64)?.try_into().map_err(|_| "Invalid private key length")?;
            let sk = SigningKey::from_bytes(&sk_bytes);
            let module_keys: Vec<String> = modules
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let payload = LicensePayload {
                installation_id,
                product: "chairbook".to_string(),
                revision,
                module_keys,
                issued_to,
                issued_at: Utc::now().to_rfc3339(),
                expires_at,
                key_id,
                is_demo_key: demo_key,
            };
            let sig = sk.sign(&serde_json::to_vec(&payload)?);
            let env = SignedLicenseEnvelope {
                payload,
                signature_b64: B64.encode(sig.to_bytes()),
            };
            fs::write(&out, serde_json::to_string_pretty(&env)?)?;
            println!("Signed license manifest written to {}", out.display());
        }
        Commands::DemoPublicKey => {
            println!("{}", B64.encode(demo_signing_key().verifying_key().as_bytes()));
        }
        Commands::Verify { public_key, manifest } => {
            let pk_b64 = fs::read_to_string(&public_key)?.trim().to_string();
            let pk_bytes: [u8; 32] = B64.decode(pk_b64)?.try_into().map_err(|_| "Invalid public key length")?;
            let vk = VerifyingKey::from_bytes(&pk_bytes)?;
            let env: SignedLicenseEnvelope = serde_json::from_str(&fs::read_to_string(&manifest)?)?;
            let sig_bytes: [u8; 64] = B64.decode(env.signature_b64.trim())?.try_into().map_err(|_| "Invalid signature length")?;
            let sig = Signature::from_bytes(&sig_bytes);
            vk.verify(&serde_json::to_vec(&env.payload)?, &sig)?;
            println!(
                "VALID license manifest: installation={} rev={} modules={:?}",
                env.payload.installation_id, env.payload.revision, env.payload.module_keys
            );
        }
    }
    Ok(())
}
