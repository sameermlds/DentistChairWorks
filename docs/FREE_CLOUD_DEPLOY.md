# Free Public Demo Deployment (Render / Docker)

This repository is pre-configured to deploy **Chairbook (Demo Edition)** for free on any Docker-compatible cloud host, pre-loaded with the sanitized Day 1 + Day 2 clinic dataset from `demo-seed/`.

> **Demo safety:** Only fictional synthetic data (`Thane Smiles Dental Care`) is included. Do **not** enter real patient names, phone numbers, or clinical records into a public demo deployment. Because free tiers use ephemeral storage, the database cleanly resets to the Day 1 + Day 2 snapshot on every restart or redeploy.

## Option A — Render Free Web Service (Recommended, no credit card)

1. **Push this folder to a GitHub repository** (`.gitignore` excludes `target/`, `frontend/node_modules/`, `frontend/dist/`, and live `data/`, while keeping `demo-seed/`):
   ```bash
   cd /Users/sam/Documents/gemeni
   git init -b main
   git add .
   git commit -m "Chairbook demo with icons, themes, print layouts, and free deploy config"
   git remote add origin https://github.com/<your-username>/<your-repo>.git
   git push -u origin main
   ```
2. Sign in to [Render](https://render.com) with GitHub.
3. Click **New + → Blueprint** (or **New + → Web Service** → connect your repo → choose **Docker** runtime and **Free** plan).
4. Render automatically detects `render.yaml` and `Dockerfile`, builds React + Rust, checks `/api/v1/health`, and gives you a public HTTPS URL:
   `https://chairbook-demo.onrender.com` (or similar).

**Good to know on Render Free:**
- Sleeps after ~15 minutes of inactivity; first load wakes in ~30–60 seconds.
- First Rust Docker build takes ~5–10 minutes; subsequent deploys are faster.
- Every restart resets the demo database back to the clean Day 1 + Day 2 snapshot.

## Option B — Any Other Free Docker Host (Koyeb, Railway, Fly.io)

Use the root `Dockerfile`:
- `docker-entrypoint.sh` automatically binds `0.0.0.0` on `$PORT` (fallback `$CHAIRBOOK_PORT` or `8080`).
- Health check endpoint: `GET /api/v1/health` → `{"status":"ok",...}`.
- Default demo env vars: `CHAIRBOOK_MODE=demo`, `CHAIRBOOK_DATA_DIR=/app/data`.
- Note: **Hugging Face Spaces** embeds apps inside an iframe by default, which is blocked by `X-Frame-Options: DENY` unless opened at the direct `*.hf.space` URL; Render/Koyeb serve top-level directly with no iframe.

## Demo Login Accounts

Password for every fictional role account: **`Chairbook@2026`**

- `owner` (Dr. Meera Deshmukh — full access across both branches)
- `reception`, `dentist`, `dentist2`, `assistant`, `billing`, `auditor`, `admin`, `buyer`, `vendor`

## Refreshing the Pre-loaded Demo Snapshot

If you update the local database and want the cloud demo to boot with the new state (without leaking session tokens), run:

```bash
python3 -c "
import sqlite3, shutil
src, dst = sqlite3.connect('data/chairbook.db'), sqlite3.connect('demo-seed/chairbook.db')
src.backup(dst); src.close()
dst.execute('DELETE FROM sessions;'); dst.execute('DELETE FROM idempotency_keys;'); dst.execute('DELETE FROM backup_records;')
dst.commit(); dst.execute('VACUUM;'); dst.close()
shutil.copy2('data/attachments/demo_synthetic_tooth26.svg', 'demo-seed/attachments/demo_synthetic_tooth26.svg')
"
```
