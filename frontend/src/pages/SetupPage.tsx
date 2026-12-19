import { useCallback, useEffect, useState } from 'react';
import {
  AlertTriangle,
  Building2,
  CheckCircle2,
  ClipboardList,
  Download,
  FileSpreadsheet,
  Percent,
  Play,
  Plus,
  Power,
  Save,
  ShieldCheck,
  Upload,
  Users,
} from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import { formatINR, formatRoleLabel, parseINRToPaise } from '../utils/format';
import { useToast } from '../components/Toast';
import type { MeResponse } from '../types';

export function SetupPage({ me }: { me: MeResponse }) {
  const { notify } = useToast();
  const [tab, setTab] = useState<'procedures' | 'clinic' | 'staff' | 'tax' | 'csv'>('procedures');
  const [clinic, setClinic] = useState<{ clinic_name: string; legal_name: string; tagline: string; phone: string; gstin: string; stationery_header: string; stationery_footer: string; version: number } | null>(null);
  const [overview, setOverview] = useState<{
    branches: { id: string; code: string; name: string; city: string; state: string }[];
    chairs: { id: string; code: string; name: string; description: string }[];
    staff: { id: string; username: string; full_name: string; role: string; can_sign_clinical: boolean; registration_number: string; speciality: string; all_branches_access: boolean }[];
    procedures: { id: string; code: string; name: string; category: string; default_fee_paise: number; effective_fee_paise: number; default_duration_minutes: number; active: boolean; has_branch_override: boolean }[];
    tax_profiles: { id: string; code: string; name: string; hsn_sac: string; tax_treatment: string; cgst_bps: number; sgst_bps: number; price_includes_tax: boolean; is_demo_illustrative: boolean }[];
  } | null>(null);

  const [newCode, setNewCode] = useState('');
  const [newName, setNewName] = useState('');
  const [newCat, setNewCat] = useState('Restorative');
  const [newFee, setNewFee] = useState('1500');
  const [dupInfo, setDupInfo] = useState<{ message: string; existing_code: string; existing_name: string; existing_fee_paise: number } | null>(null);

  const [csvText, setCsvText] = useState('code,name,category,fee_inr,duration_minutes,requires_tooth\nFILL09,GIC Filling,Restorative,1200.00,30,true\nBAD01,Invalid Row,General,not-a-number,30,false');
  const [csvResult, setCsvResult] = useState<{ dry_run: boolean; valid_count?: number; error_count?: number; errors?: { row: number; field: string; error: string }[]; error_csv?: string } | null>(null);

  const load = useCallback(async () => {
    const [c, o] = await Promise.all([
      apiRequest<typeof clinic>('/setup/clinic'),
      apiRequest<typeof overview>('/setup/overview'),
    ]);
    setClinic(c);
    setOverview(o);
  }, []);

  useEffect(() => {
    load().catch(() => {});
  }, [load]);

  async function saveClinic(e: React.FormEvent) {
    e.preventDefault();
    if (!clinic) return;
    try {
      await apiRequest('/setup/clinic', { method: 'PUT', body: JSON.stringify(clinic) });
      notify('Clinic profile and stationery saved.');
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Save failed', 'error');
    }
  }

  async function addProcedure(e: React.FormEvent) {
    e.preventDefault();
    setDupInfo(null);
    const paise = parseINRToPaise(newFee) ?? 0;
    try {
      await apiRequest('/setup/procedures', {
        method: 'POST',
        body: JSON.stringify({ code: newCode, name: newName, category: newCat, default_fee_paise: paise }),
      });
      notify(`Added procedure ${newCode.toUpperCase()}.`);
      setNewCode('');
      setNewName('');
      load();
    } catch (err: unknown) {
      if (err instanceof ApiClientError && err.detail.code === 'DUPLICATE_CODE') {
        setDupInfo({
          message: err.detail.message,
          existing_code: String(err.detail.context.existing_code || newCode),
          existing_name: String(err.detail.context.existing_name || ''),
          existing_fee_paise: Number(err.detail.context.existing_fee_paise || 0),
        });
      } else {
        notify(err instanceof ApiClientError ? err.detail.message : 'Failed', 'error');
      }
    }
  }

  async function toggleActive(id: string, active: boolean) {
    await apiRequest(`/setup/procedures/${id}`, { method: 'PATCH', body: JSON.stringify({ active }) });
    notify(active ? 'Procedure reactivated.' : 'Procedure deactivated (historical references preserved).');
    load();
  }

  async function runCsv(dryRun: boolean) {
    try {
      const res = await apiRequest<typeof csvResult>('/setup/procedures/import-csv', {
        method: 'POST',
        body: JSON.stringify({ csv_text: csvText, dry_run: dryRun, duplicate_policy: 'error' }),
      });
      setCsvResult(res);
      if (!dryRun) {
        notify('CSV import committed atomically.');
        load();
      }
    } catch (err: unknown) {
      if (err instanceof ApiClientError) {
        setCsvResult({
          dry_run: false,
          error_count: Array.isArray(err.detail.context?.errors) ? err.detail.context.errors.length : 1,
          errors: (err.detail.context?.errors as { row: number; field: string; error: string }[]) || [],
          error_csv: String(err.detail.context?.error_csv || ''),
        });
        notify(err.detail.message, 'error');
      }
    }
  }

  return (
    <div>
      <div className="tabs">
        <button type="button" className={`tab-btn ${tab === 'procedures' ? 'active' : ''}`} onClick={() => setTab('procedures')}><ClipboardList size={14} /> Procedures &amp; Fees</button>
        <button type="button" className={`tab-btn ${tab === 'clinic' ? 'active' : ''}`} onClick={() => setTab('clinic')}><Building2 size={14} /> Clinic &amp; Stationery</button>
        <button type="button" className={`tab-btn ${tab === 'staff' ? 'active' : ''}`} onClick={() => setTab('staff')}><Users size={14} /> Staff &amp; RBAC</button>
        <button type="button" className={`tab-btn ${tab === 'tax' ? 'active' : ''}`} onClick={() => setTab('tax')}><Percent size={14} /> GST / Tax Profiles</button>
        <button type="button" className={`tab-btn ${tab === 'csv' ? 'active' : ''}`} onClick={() => setTab('csv')}><FileSpreadsheet size={14} /> CSV Import</button>
      </div>

      {tab === 'procedures' && overview && (
        <div>
          {me.user.has_setup_write && (
            <form className="panel panel-body" onSubmit={addProcedure} style={{ marginBottom: 14 }}>
              {dupInfo && (
                <div className="callout callout-warn">
                  <strong>{dupInfo.message}</strong>
                  <div>Existing: <span className="mono">{dupInfo.existing_code}</span> — {dupInfo.existing_name} ({formatINR(dupInfo.existing_fee_paise)}). Draft preserved so you can edit or choose a new code.</div>
                </div>
              )}
              <div className="form-row-3">
                <div className="field"><label>Code (normalized uppercase)</label><input className="input mono" value={newCode} onChange={(e) => setNewCode(e.target.value)} placeholder="e.g. RCT01" required /></div>
                <div className="field"><label>Procedure name</label><input className="input" value={newName} onChange={(e) => setNewName(e.target.value)} required /></div>
                <div className="field"><label>Fee (₹)</label><input className="input tabular" value={newFee} onChange={(e) => setNewFee(e.target.value)} required /></div>
              </div>
              <button type="submit" className="btn btn-primary btn-sm"><Plus size={13} /> Add procedure</button>
            </form>
          )}
          <div className="table-wrap">
            <table className="cb-table">
              <thead><tr><th>Code</th><th>Name</th><th>Category</th><th className="text-right">Effective Fee</th><th>Dur</th><th>Status</th><th>Action</th></tr></thead>
              <tbody>
                {overview.procedures.map((p) => (
                  <tr key={p.id}>
                    <td className="mono">{p.code}</td>
                    <td>{p.name}</td>
                    <td>{p.category}</td>
                    <td className="text-right tabular">{formatINR(p.effective_fee_paise)} {p.has_branch_override && <span className="badge badge-indigo">Branch</span>}</td>
                    <td className="tabular">{p.default_duration_minutes}m</td>
                    <td>{p.active ? <span className="badge badge-ok"><CheckCircle2 size={11} /> Active</span> : <span className="badge badge-neutral">Inactive</span>}</td>
                    <td>
                      {me.user.has_setup_write && (
                        <button type="button" className="btn btn-sm" onClick={() => toggleActive(p.id, !p.active)}>
                          <Power size={12} /> {p.active ? 'Deactivate' : 'Reactivate'}
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {tab === 'clinic' && clinic && (
        <form className="panel panel-body" onSubmit={saveClinic} style={{ maxWidth: 680 }}>
          <div className="form-row">
            <div className="field"><label>Clinic name</label><input className="input" value={clinic.clinic_name} onChange={(e) => setClinic({ ...clinic, clinic_name: e.target.value })} required /></div>
            <div className="field"><label>GSTIN (illustrative)</label><input className="input mono" value={clinic.gstin} onChange={(e) => setClinic({ ...clinic, gstin: e.target.value })} /></div>
          </div>
          <div className="field"><label>Legal entity name</label><input className="input" value={clinic.legal_name} onChange={(e) => setClinic({ ...clinic, legal_name: e.target.value })} /></div>
          <div className="field"><label>Stationery header</label><input className="input" value={clinic.stationery_header} onChange={(e) => setClinic({ ...clinic, stationery_header: e.target.value })} /></div>
          <div className="field"><label>Stationery footer</label><input className="input" value={clinic.stationery_footer} onChange={(e) => setClinic({ ...clinic, stationery_footer: e.target.value })} /></div>
          {me.user.has_setup_write && <button type="submit" className="btn btn-primary"><Save size={14} /> Save clinic settings</button>}
        </form>
      )}

      {tab === 'staff' && overview && (
        <div className="table-wrap">
          <table className="cb-table">
            <thead><tr><th>User</th><th>Role</th><th>Registration</th><th>Speciality</th><th>Can Sign?</th><th>Branches</th></tr></thead>
            <tbody>
              {overview.staff.map((s) => (
                <tr key={s.id}>
                  <td><strong>{s.full_name}</strong><div className="mono text-muted" style={{ fontSize: 11 }}>{s.username}</div></td>
                  <td>{formatRoleLabel(s.role)}</td>
                  <td className="mono">{s.registration_number || '—'}</td>
                  <td>{s.speciality || '—'}</td>
                  <td>{s.can_sign_clinical ? <span className="badge badge-ok"><ShieldCheck size={11} /> Yes</span> : <span className="badge badge-neutral">No</span>}</td>
                  <td>{s.all_branches_access ? 'All branches' : 'Assigned only'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {tab === 'tax' && overview && (
        <div>
          <div className="callout callout-warn cb-callout-row">
            <AlertTriangle size={15} />
            <span>Illustrative Demo Tax Profiles Only — confirm GST exemption/taxability, HSN/SAC codes, and effective dates with a qualified Indian Chartered Accountant before go-live.</span>
          </div>
          <div className="table-wrap">
            <table className="cb-table">
              <thead><tr><th>Code</th><th>Name</th><th>HSN/SAC</th><th>Treatment</th><th>CGST/SGST</th><th>Pricing</th></tr></thead>
              <tbody>
                {overview.tax_profiles.map((t) => (
                  <tr key={t.id}>
                    <td className="mono">{t.code}</td>
                    <td>{t.name}</td>
                    <td className="mono">{t.hsn_sac || '—'}</td>
                    <td><span className={`badge ${t.tax_treatment === 'review_required' ? 'badge-danger' : 'badge-neutral'}`}>{t.tax_treatment}</span></td>
                    <td className="tabular">{(t.cgst_bps / 100).toFixed(2)}% / {(t.sgst_bps / 100).toFixed(2)}%</td>
                    <td>{t.price_includes_tax ? 'Tax inclusive' : 'Tax exclusive'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {tab === 'csv' && (
        <div className="panel panel-body">
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 8 }}>
            <strong className="cb-icon-title"><FileSpreadsheet size={15} /> Procedure Master CSV Import (Dry run + Atomic commit)</strong>
            <a className="btn btn-sm" href="/api/v1/setup/procedures/csv-template"><Download size={13} /> Download CSV template</a>
          </div>
          <textarea className="textarea mono" style={{ minHeight: 120 }} value={csvText} onChange={(e) => setCsvText(e.target.value)} />
          <div style={{ display: 'flex', gap: 8, marginTop: 10 }}>
            <button type="button" className="btn" onClick={() => runCsv(true)}><Play size={13} /> Run dry run</button>
            <button type="button" className="btn btn-primary" onClick={() => runCsv(false)}><Upload size={13} /> Commit import</button>
          </div>
          {csvResult && (
            <div style={{ marginTop: 12 }}>
              <div className={`callout ${(csvResult.error_count || 0) > 0 ? 'callout-danger' : 'callout-ok'}`}>
                Valid rows: {csvResult.valid_count ?? 0} · Row errors: {csvResult.error_count ?? 0}
              </div>
              {csvResult.errors?.map((e, i) => (
                <div key={i} className="mono" style={{ fontSize: 12, color: 'var(--status-danger)' }}>
                  Row {e.row} [{e.field}]: {e.error}
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
