# Secure Multi-Counter LAN Setup Guide

Chairbook binds to `127.0.0.1:8080` (loopback only) by default. **NEVER share a SQLite `.db` file over SMB, Windows File Sharing, Dropbox, Google Drive, or NFS.** The Rust server binary must remain the sole database owner.

## Recommended Multi-Counter Clinic Topology

1. **Single Clinic Host PC** (desktop/mini-PC on UPS in the clinic office):
   - Runs `chairbook-server` bound to `127.0.0.1:8080`.
   - Stores SQLite database, WAL files, and encrypted backups on a local SSD (BitLocker / FileVault enabled).
2. **Local HTTPS Reverse Proxy (Caddy or nginx)** on the host PC:
   - Terminates TLS using a local CA certificate installed on clinic tablets/counters.
   - Proxies `https://chairbook.local` → `http://127.0.0.1:8080`.
   - Ensures `HttpOnly; SameSite=Lax; Secure` session cookies and protects patient data in transit over clinic Wi-Fi/Ethernet.
3. **Firewall Rules**:
   - Allow inbound TCP `443` **only** from the clinic private LAN subnet (e.g., `192.168.10.0/24`).
   - Block inbound TCP `8080` directly from the LAN and never expose Chairbook to the public internet without a vetted VPN and security audit.
4. **Workstation & Tablet Hardening**:
   - Separate named logins per staff member (no shared `reception` passwords in production).
   - Rely on Chairbook's idle workstation lock (configurable in Setup).
   - Use a dedicated guest Wi-Fi VLAN for patients completely isolated from the clinic counter VLAN.

## Limits of In-App Audit Protection
Chairbook enforces append-only `audit_events` via SQLite `BEFORE UPDATE` and `BEFORE DELETE` triggers and never exposes edit/delete APIs. However, an administrator with direct operating-system root access to the SQLite file could still replace or alter the file outside the application. Mitigate with OS-level least privilege, encrypted disk storage, and off-site checksummed encrypted backups.
