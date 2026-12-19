# Backup, Transfer & Recovery Guide

Chairbook **never** copies a live SQLite `.db` file directly. Backups use SQLite's consistent online `VACUUM INTO` snapshot, bundled with managed attachments and a SHA-256 `manifest.json` inside an **AES-256-GCM encrypted portable archive** (key derived via **Argon2id**).

## Archive Contents (`.cbk`)
- `database.sqlite` — Consistent online SQLite backup
- `attachments/*` — All managed non-archived clinical files (secrets & vendor keys excluded)
- `manifest.json` — App version, schema version, `installation_id`, DB SHA-256, per-attachment SHA-256, and **dental-specific reconciliation totals** (patients, active appointments, tooth findings, signed notes, addenda, consents, attachment hashes verified, total invoiced, receipts, unallocated advances, unpaid balance, lab cases, audit events)

## Creating & Verifying a Backup
1. Sign in as **`owner`** or **`admin`**.
2. Go to **Audit & Backup → Encrypted Backup & Transfer**.
3. Enter a strong passphrase (8+ characters) and click **Create encrypted backup**.
4. Click **Verify staging** to decrypt into an isolated temporary folder, check SQLite `PRAGMA integrity_check`, `PRAGMA foreign_key_check`, verify every file checksum, and recompute all dental reconciliation totals **without touching live data**.

## Moving to a New PC (Transfer Procedure)
1. Take a fresh encrypted backup and download it to encrypted removable media.
2. On the new PC, install Chairbook and verify the archive in staging before switching live traffic.
3. Keep a recovery copy of the previous `data/` folder before any atomic cutover.
4. **Key recovery**: The backup passphrase is never stored inside the archive or database. Store it in the clinic's offline password manager / physical safe.
5. **License reissue**: If moving to a new customer `installation_id`, request a reissued signed manifest from the vendor.

## Restoring After a Failed Migration
Before upgrading Chairbook to a newer schema version, create an encrypted backup. If an upgrade fails, stop `chairbook-server`, restore the pre-upgrade `database.sqlite` + `attachments/` from the verified archive into `data/`, and restart the prior binary version.
