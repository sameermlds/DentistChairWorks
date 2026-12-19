import { useCallback, useEffect, useState } from 'react';
import {
  CheckCircle2,
  DatabaseBackup,
  Download,
  ExternalLink,
  FileCheck2,
  FileClock,
  FileSignature,
  IndianRupee,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Users,
} from 'lucide-react';
import { ToothMiniIcon } from '../components/DentalChairIcon';
import { apiRequest, ApiClientError } from '../api/client';
import { formatDateIN, formatINR } from '../utils/format';
import { useToast } from '../components/Toast';

export function AdminPage() {
  const { notify } = useToast();
  const [tab, setTab] = useState<'audit' | 'backups' | 'sync'>('audit');
  const [audit, setAudit] = useState<{
    events: { id: string; actor_name: string; actor_role: string; entity_type: string; action: string; reason: string; created_at: string }[];
    security_denials: { id: string; actor_role: string; endpoint: string; error_code: string; safe_reason: string; created_at: string }[];
  } | null>(null);
  const [backups, setBackups] = useState<{
    current_reconciliation: { patients_count: number; active_appointments_count: number; tooth_findings_count: number; signed_notes_count: number; attachment_hashes_verified: number; total_invoiced_paise: number; total_receipts_paise: number; total_unpaid_balance_paise: number };
    backups: { id: string; filename: string; size_bytes: number; sha256_hash: string; schema_version: number; status: string; created_at: string }[];
  } | null>(null);
  const [passphrase, setPassphrase] = useState('DemoBackup@2026');
  const [syncData, setSyncData] = useState<{ cursor: number; next_cursor: number; clinical_included: boolean; changes: { cursor: number; entity_type: string; op: string; sensitivity: string; changed_at: string }[] } | null>(null);

  const load = useCallback(async () => {
    try {
      const [a, b, s] = await Promise.all([
        apiRequest<typeof audit>('/admin/audit'),
        apiRequest<typeof backups>('/admin/backups'),
        apiRequest<typeof syncData>('/sync/changes?cursor=0'),
      ]);
      setAudit(a);
      setBackups(b);
      setSyncData(s);
    } catch (e: unknown) {
      notify(e instanceof ApiClientError ? e.detail.message : 'Unable to load admin view', 'error');
    }
  }, [notify]);

  useEffect(() => {
    load();
  }, [load]);

  async function createBackup() {
    try {
      const res = await apiRequest<{ filename: string }>('/admin/backups', {
        method: 'POST',
        body: JSON.stringify({ passphrase }),
      });
      notify(`Encrypted portable backup created: ${res.filename}`);
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Backup failed', 'error');
    }
  }

  async function verifyBackup(filename: string) {
    try {
      await apiRequest('/admin/backups/verify', {
        method: 'POST',
        body: JSON.stringify({ filename, passphrase }),
      });
      notify(`Verified ${filename} in staging (checksums, FK check & dental totals match).`);
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Verification failed', 'error');
    }
  }

  return (
    <div>
      <div className="tabs">
        <button type="button" className={`tab-btn ${tab === 'audit' ? 'active' : ''}`} onClick={() => setTab('audit')}><ShieldAlert size={14} /> Audit &amp; Security Denials</button>
        <button type="button" className={`tab-btn ${tab === 'backups' ? 'active' : ''}`} onClick={() => setTab('backups')}><DatabaseBackup size={14} /> Encrypted Backup &amp; Transfer</button>
        <button type="button" className={`tab-btn ${tab === 'sync' ? 'active' : ''}`} onClick={() => setTab('sync')}><RefreshCw size={14} /> Mobile Sync &amp; OpenAPI</button>
      </div>

      {tab === 'audit' && audit && (
        <div>
          <h3 className="cb-section-heading"><ShieldAlert size={15} /> Security Denials Log (Separate from Business Audit)</h3>
          <div className="table-wrap" style={{ marginBottom: 16 }}>
            <table className="cb-table">
              <thead><tr><th>Date</th><th>Role</th><th>Endpoint</th><th>Code</th><th>Safe Reason</th></tr></thead>
              <tbody>
                {audit.security_denials.map((d) => (
                  <tr key={d.id}>
                    <td className="tabular">{formatDateIN(d.created_at)}</td>
                    <td>{d.actor_role}</td>
                    <td className="mono">{d.endpoint}</td>
                    <td className="mono">{d.error_code}</td>
                    <td>{d.safe_reason}</td>
                  </tr>
                ))}
                {audit.security_denials.length === 0 && <tr><td colSpan={5} className="text-muted">No denied access attempts logged.</td></tr>}
              </tbody>
            </table>
          </div>

          <h3 className="cb-section-heading"><FileClock size={15} /> Append-Only Business Audit Trail (No Clinical Text Stored)</h3>
          <div className="table-wrap">
            <table className="cb-table">
              <thead><tr><th>Date</th><th>Actor</th><th>Entity</th><th>Action</th><th>Reason</th></tr></thead>
              <tbody>
                {audit.events.map((e) => (
                  <tr key={e.id}>
                    <td className="tabular">{formatDateIN(e.created_at)}</td>
                    <td>{e.actor_name} <span className="text-muted">({e.actor_role})</span></td>
                    <td className="mono">{e.entity_type}</td>
                    <td className="mono">{e.action}</td>
                    <td>{e.reason}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {tab === 'backups' && backups && (
        <div>
          <div className="summary-strip">
            <div className="summary-cell"><div className="summary-label"><Users size={12} /> Patients</div><div className="summary-value">{backups.current_reconciliation.patients_count}</div></div>
            <div className="summary-cell"><div className="summary-label"><FileSignature size={12} /> Signed Notes</div><div className="summary-value">{backups.current_reconciliation.signed_notes_count}</div></div>
            <div className="summary-cell"><div className="summary-label"><ToothMiniIcon size={12} /> Tooth Findings</div><div className="summary-value">{backups.current_reconciliation.tooth_findings_count}</div></div>
            <div className="summary-cell"><div className="summary-label"><FileCheck2 size={12} /> Verified Files</div><div className="summary-value">{backups.current_reconciliation.attachment_hashes_verified}</div></div>
            <div className="summary-cell"><div className="summary-label"><IndianRupee size={12} /> Unpaid Due</div><div className="summary-value">{formatINR(backups.current_reconciliation.total_unpaid_balance_paise)}</div></div>
          </div>

          <div className="panel panel-body" style={{ display: 'flex', gap: 10, alignItems: 'flex-end', flexWrap: 'wrap', marginBottom: 14 }}>
            <div className="field" style={{ margin: 0, width: 240 }}>
              <label>Archive passphrase (AES-256-GCM + Argon2id)</label>
              <input className="input" type="password" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} />
            </div>
            <button type="button" className="btn btn-primary" onClick={createBackup}><ShieldCheck size={14} /> Create encrypted backup</button>
            <a className="btn" href="/api/v1/admin/export-json"><Download size={14} /> Export open JSON summary</a>
          </div>

          <div className="table-wrap">
            <table className="cb-table">
              <thead><tr><th>Archive</th><th>Date</th><th>Schema</th><th className="text-right">Size</th><th>SHA-256</th><th>Actions</th></tr></thead>
              <tbody>
                {backups.backups.map((b) => (
                  <tr key={b.id}>
                    <td className="mono">{b.filename}</td>
                    <td className="tabular">{formatDateIN(b.created_at)}</td>
                    <td className="tabular">v{b.schema_version}</td>
                    <td className="text-right tabular">{Math.round(b.size_bytes / 1024)} KB</td>
                    <td className="mono">{b.sha256_hash.slice(0, 12)}…</td>
                    <td style={{ display: 'flex', gap: 5 }}>
                      <button type="button" className="btn btn-sm" onClick={() => verifyBackup(b.filename)}><CheckCircle2 size={12} /> Verify staging</button>
                      <a className="btn btn-sm" href={`/api/v1/admin/backups/${b.filename}/download`}><Download size={12} /> Download</a>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {tab === 'sync' && syncData && (
        <div className="panel panel-body">
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 10 }}>
            <div>
              <strong>Scoped Mobile Change Feed</strong> · Cursor: <span className="mono">{syncData.next_cursor}</span> · Clinical included: <strong>{syncData.clinical_included ? 'Yes' : 'No (redacted)'}</strong>
            </div>
            <a className="btn btn-sm" href="/api/v1/openapi.json" target="_blank" rel="noreferrer"><ExternalLink size={12} /> Open OpenAPI 3.1 JSON</a>
          </div>
          <div className="table-wrap">
            <table className="cb-table">
              <thead><tr><th>Cursor</th><th>Entity</th><th>Op</th><th>Sensitivity</th><th>Timestamp</th></tr></thead>
              <tbody>
                {syncData.changes.map((c) => (
                  <tr key={c.cursor}>
                    <td className="mono">{c.cursor}</td>
                    <td className="mono">{c.entity_type}</td>
                    <td>{c.op}</td>
                    <td>{c.sensitivity}</td>
                    <td className="tabular">{formatDateIN(c.changed_at)}</td>
                  </tr>
                ))}
                {syncData.changes.length === 0 && <tr><td colSpan={5} className="text-muted">No sync events recorded yet. Book a visit to emit a live operational change entry.</td></tr>}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}
