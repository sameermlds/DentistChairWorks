import { useCallback, useEffect, useState } from 'react';
import {
  CheckCircle2,
  CircleOff,
  FileKey2,
  GitPullRequest,
  Info,
  KeyRound,
  Layers,
  Send,
  ShieldCheck,
} from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import { formatDateIN, formatINR } from '../utils/format';
import { useToast } from '../components/Toast';
import type { MeResponse } from '../types';

export function ModulesPage({
  me,
  onReloadMe,
}: {
  me: MeResponse;
  onReloadMe: () => void;
}) {
  const { notify } = useToast();
  const [data, setData] = useState<{
    installation_id: string;
    enabled_modules: string[];
    entitlement_source: string;
    catalogue: { key: string; name: string; tier: string; summary: string; demo_one_time_paise: number; demo_monthly_paise: number; enabled: boolean; is_core: boolean }[];
    bundles: { name: string; modules: string[]; note: string }[];
    licenses: { id: string; revision: number; module_keys: string[]; issued_to: string; is_demo_key: boolean; imported_at: string }[];
    change_requests: { id: string; cr_number: string; request_kind: string; title: string; business_reason: string; status: string; quote_one_time_paise: number; quote_recurring_paise: number; requester_name: string }[];
  } | null>(null);

  const [crTitle, setCrTitle] = useState('');
  const [crReason, setCrReason] = useState('');
  const [crAccept, setCrAccept] = useState('');
  const [licJson, setLicJson] = useState('');
  const [licError, setLicError] = useState<string | null>(null);

  const load = useCallback(() => {
    apiRequest<typeof data>('/modules/overview')
      .then(setData)
      .catch((e: unknown) => notify(e instanceof ApiClientError ? e.detail.message : 'Unable to load modules', 'error'));
  }, [notify]);

  useEffect(() => {
    load();
  }, [load]);

  async function submitCr(e: React.FormEvent) {
    e.preventDefault();
    try {
      await apiRequest('/modules/change-requests', {
        method: 'POST',
        body: JSON.stringify({ request_kind: 'custom_feature', title: crTitle, business_reason: crReason, acceptance_criteria: crAccept }),
      });
      notify('Change request submitted.');
      setCrTitle('');
      setCrReason('');
      setCrAccept('');
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Submit failed', 'error');
    }
  }

  async function crAction(id: string, action: string) {
    try {
      await apiRequest(`/modules/change-requests/${id}/transition`, {
        method: 'POST',
        body: JSON.stringify({
          action,
          quote_one_time_paise: action === 'quote' ? 250000 : 0,
          note: `Transitioned via Modules screen (${action})`,
        }),
      });
      notify(`CR updated to ${action}. Approval alone never enables modules.`);
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Action denied', 'error');
    }
  }

  async function demoSign(modules: string[]) {
    try {
      const res = await apiRequest<{ envelope: unknown }>('/modules/license/demo-sign', {
        method: 'POST',
        body: JSON.stringify({ module_keys: modules }),
      });
      setLicJson(JSON.stringify(res.envelope, null, 2));
      notify('Generated Ed25519 demo-signed manifest (DEMO KEY ONLY).');
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Only vendor role can sign', 'error');
    }
  }

  async function importLicense() {
    setLicError(null);
    try {
      const envelope = JSON.parse(licJson);
      await apiRequest('/modules/license/import', {
        method: 'POST',
        body: JSON.stringify({ envelope }),
      });
      notify('Signed license manifest verified & imported.');
      load();
      onReloadMe();
    } catch (err: unknown) {
      setLicError(err instanceof ApiClientError ? err.detail.message : 'Invalid JSON or signature');
    }
  }

  if (!data) return <div className="text-muted">Loading module catalogue…</div>;

  return (
    <div>
      <div className="callout callout-info cb-callout-row">
        <Info size={15} />
        <span>Installation ID: <strong className="mono">{data.installation_id}</strong> · Source: <strong>{data.entitlement_source}</strong> · Editable INR demo figures below are illustrative examples only, not agreed commercial rates.</span>
      </div>

      <h3 className="cb-section-heading"><Layers size={15} /> Bundle Comparison &amp; Module Catalogue</h3>
      <div className="table-wrap" style={{ marginBottom: 18 }}>
        <table className="cb-table">
          <thead><tr><th>Module</th><th>Tier</th><th>Status</th><th className="text-right">Demo One-Time</th><th className="text-right">Demo Monthly</th><th>Capabilities</th></tr></thead>
          <tbody>
            {data.catalogue.map((m) => (
              <tr key={m.key}>
                <td><strong>{m.name}</strong><div className="mono text-muted" style={{ fontSize: 11 }}>{m.key}</div></td>
                <td>{m.tier}</td>
                <td>{m.enabled ? <span className="badge badge-ok"><CheckCircle2 size={11} /> Enabled</span> : <span className="badge badge-neutral"><CircleOff size={11} /> Off</span>}</td>
                <td className="text-right tabular">{formatINR(m.demo_one_time_paise)}</td>
                <td className="text-right tabular">{formatINR(m.demo_monthly_paise)}</td>
                <td style={{ fontSize: 12 }}>{m.summary}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <div className="chairside-grid">
        <div className="panel">
          <div className="panel-header"><h3 className="panel-title"><GitPullRequest size={14} /> Change Requests ({data.change_requests.length})</h3></div>
          <div className="panel-body">
            {data.change_requests.map((cr) => (
              <div key={cr.id} style={{ borderBottom: '1px solid var(--rule-hairline)', padding: '8px 0' }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                  <strong>{cr.cr_number} — {cr.title}</strong>
                  <span className="badge badge-indigo">{cr.status}</span>
                </div>
                <div className="text-muted" style={{ fontSize: 12 }}>{cr.business_reason} · Quote: {formatINR(cr.quote_one_time_paise)}</div>
                <div style={{ display: 'flex', gap: 5, marginTop: 6 }}>
                  {me.user.has_vendor_access && cr.status === 'submitted' && (
                    <button type="button" className="btn btn-sm" onClick={() => crAction(cr.id, 'quote')}>Add quote</button>
                  )}
                  {me.user.has_buyer_access && cr.status === 'quoted' && (
                    <button type="button" className="btn btn-sm btn-primary" onClick={() => crAction(cr.id, 'approve')}>Approve CR</button>
                  )}
                </div>
              </div>
            ))}
            {me.user.has_buyer_access && (
              <form onSubmit={submitCr} style={{ marginTop: 12 }}>
                <div className="field"><label>Request title</label><input className="input" value={crTitle} onChange={(e) => setCrTitle(e.target.value)} required /></div>
                <div className="field"><label>Business reason</label><input className="input" value={crReason} onChange={(e) => setCrReason(e.target.value)} required /></div>
                <div className="field"><label>Acceptance criteria</label><input className="input" value={crAccept} onChange={(e) => setCrAccept(e.target.value)} required /></div>
                <button type="submit" className="btn btn-primary btn-sm"><Send size={13} /> Submit Change Request</button>
              </form>
            )}
          </div>
        </div>

        <div className="panel">
          <div className="panel-header"><h3 className="panel-title"><KeyRound size={14} /> Offline Ed25519 Signed License Import</h3></div>
          <div className="panel-body">
            {licError && <div className="callout callout-danger">{licError}</div>}
            <div style={{ fontSize: 12, marginBottom: 8 }}>
              Latest imported: Rev <strong>{data.licenses[0]?.revision ?? 0}</strong> ({data.licenses[0] ? formatDateIN(data.licenses[0].imported_at) : 'none'}).
              Private signing keys stay strictly outside customer installations.
            </div>
            {me.presenter_switch_allowed && me.user.has_vendor_access && (
              <div style={{ display: 'flex', gap: 6, marginBottom: 8, flexWrap: 'wrap' }}>
                <button type="button" className="btn btn-sm" onClick={() => demoSign(['core'])}><FileKey2 size={12} /> Demo sign: Core</button>
                <button type="button" className="btn btn-sm" onClick={() => demoSign(['core', 'laboratory', 'recall_crm', 'practice_analytics'])}><FileKey2 size={12} /> Demo sign: Growth</button>
              </div>
            )}
            <textarea className="textarea mono" style={{ minHeight: 130 }} value={licJson} onChange={(e) => setLicJson(e.target.value)} placeholder="Paste signed license manifest JSON here…" />
            <button type="button" className="btn btn-primary btn-sm" style={{ marginTop: 8 }} onClick={importLicense}>
              <ShieldCheck size={13} /> Verify signature &amp; import
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
