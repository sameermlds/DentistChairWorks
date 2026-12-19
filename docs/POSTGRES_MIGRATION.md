# Future PostgreSQL Migration Guide

Chairbook is built as a modular monolith with explicit SQLite migrations (`0001_initial_schema.sql`, `0002_extensions_and_sync.sql`), stable UUID primary keys independent of printed sequential numbers, and an open JSON export (`/api/v1/admin/export-json`).

> **Note**: Only SQLite backup/restore transfers are implemented and tested in this demo release. PostgreSQL support is a documented future port.

## Key Mapping Differences (SQLite → PostgreSQL)
| Concept | SQLite (Current) | PostgreSQL (Port Target) |
|---|---|---|
| Primary Keys | `TEXT` UUID | `UUID` |
| Money / Qty / Rates | `INTEGER` paise / milli / bps | `BIGINT` paise / milli / bps |
| Timestamps | `TEXT` UTC ISO-8601 | `TIMESTAMPTZ` |
| Business Dates | `TEXT` `YYYY-MM-DD` | `DATE` |
| Booleans | `INTEGER` `0/1` with `CHECK` | `BOOLEAN` |
| JSON Snapshots | `TEXT` JSON | `JSONB` |
| Write Locking | `BEGIN IMMEDIATE` | `SELECT ... FOR UPDATE` on `document_series` + exclusion constraints |
| Overlap Prevention | Transactional check in `BEGIN IMMEDIATE` | PostgreSQL `EXCLUDE USING gist` on `(chair_id, tstzrange)` |
| Sync Cursor | `INTEGER PRIMARY KEY AUTOINCREMENT` | `BIGSERIAL` |
| Immutable Triggers | SQLite `RAISE(ABORT, ...)` | PL/pgSQL `RAISE EXCEPTION` trigger functions |

## Cutover & Validation Checklist
1. Export open JSON summary + totals from SQLite via `/api/v1/admin/export-json`.
2. Load tables in topological foreign-key order inside PostgreSQL transactions.
3. Reconcile exact row counts, SHA-256 attachment hashes, signed notes + addenda counts, and exact paise sums for invoiced, receipts, unallocated advances, and unpaid balances.
4. Keep the original SQLite `data/` directory read-only as an instant rollback target during initial parallel verification.
