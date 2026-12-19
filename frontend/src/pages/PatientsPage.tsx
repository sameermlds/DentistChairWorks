import { useCallback, useEffect, useState } from 'react';
import {
  AlertTriangle,
  Ban,
  PhoneIncoming,
  ReceiptIndianRupee,
  Search,
  Stethoscope,
  UserPlus,
  UserRound,
  Users,
  Wallet,
  X,
} from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import type { MeResponse, PatientSummary } from '../types';
import { formatDateIN, formatINR } from '../utils/format';
import { StatusBadge } from '../components/StatusBadge';
import { useToast } from '../components/Toast';

export function PatientsPage({
  me,
  onOpenChairside,
}: {
  me: MeResponse;
  onOpenChairside: (patientId: string) => void;
}) {
  const { notify } = useToast();
  const [tab, setTab] = useState<'patients' | 'enquiries'>('patients');
  const [q, setQ] = useState('');
  const [patients, setPatients] = useState<PatientSummary[]>([]);
  const [enquiries, setEnquiries] = useState<{ id: string; full_name: string; phone: string; concern_summary: string; call_outcome: string; non_conversion_reason: string; status: string }[]>([]);
  const [selected, setSelected] = useState<{
    patient: PatientSummary & { address_line1?: string; guardian_name?: string; legal_hold?: boolean };
    financial_summary: { unallocated_advance_paise: number; outstanding_balance_paise: number };
    family_links: { related_patient_id: string; patient_number: string; full_name: string; phone: string; relationship: string; shares_phone: boolean }[];
    privacy_requests: { id: string; request_type: string; requester_name: string; status: string }[];
  } | null>(null);

  const [regOpen, setRegOpen] = useState(false);
  const [fullName, setFullName] = useState('');
  const [phone, setPhone] = useState('');
  const [dob, setDob] = useState('');
  const [lang, setLang] = useState('en');
  const [guardian, setGuardian] = useState('');
  const [dups, setDups] = useState<{ id: string; patient_number: string; full_name: string; phone: string }[]>([]);

  const load = useCallback(async () => {
    const [p, e] = await Promise.all([
      apiRequest<{ patients: PatientSummary[] }>(`/patients?q=${encodeURIComponent(q)}&limit=100`),
      apiRequest<{ enquiries: typeof enquiries }>('/enquiries'),
    ]);
    setPatients(p.patients);
    setEnquiries(e.enquiries);
  }, [q]);

  useEffect(() => {
    load().catch(() => {});
  }, [load]);

  async function inspectPatient(id: string) {
    const res = await apiRequest<typeof selected>(`/patients/${id}`);
    setSelected(res);
  }

  async function checkDuplicates(val: string) {
    setPhone(val);
    if (val.trim().length >= 8) {
      const res = await apiRequest<{ matches: typeof dups }>(`/patients/duplicates?phone=${encodeURIComponent(val)}&name=${encodeURIComponent(fullName)}`);
      setDups(res.matches);
    } else {
      setDups([]);
    }
  }

  async function submitRegister(e: React.FormEvent) {
    e.preventDefault();
    try {
      const res = await apiRequest<{ id: string; patient_number: string }>('/patients', {
        method: 'POST',
        body: JSON.stringify({
          full_name: fullName,
          phone,
          date_of_birth: dob || undefined,
          preferred_language: lang,
          guardian_name: guardian,
        }),
      });
      notify(`Registered ${fullName} (${res.patient_number}).`);
      setRegOpen(false);
      setFullName('');
      setPhone('');
      setDob('');
      setGuardian('');
      setDups([]);
      load();
      inspectPatient(res.id);
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Registration failed', 'error');
    }
  }

  async function convertEnquiry(id: string) {
    try {
      const res = await apiRequest<{ patient_id: string; patient_number: string }>(`/enquiries/${id}/convert`, { method: 'POST' });
      notify(`Converted enquiry to patient ${res.patient_number}.`);
      load();
      setTab('patients');
      inspectPatient(res.patient_id);
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Conversion failed', 'error');
    }
  }

  return (
    <div>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10, marginBottom: 12 }}>
        <div className="tabs" style={{ margin: 0, border: 'none' }}>
          <button type="button" className={`tab-btn ${tab === 'patients' ? 'active' : ''}`} onClick={() => setTab('patients')}>
            <Users size={14} /> Patients ({patients.length})
          </button>
          <button type="button" className={`tab-btn ${tab === 'enquiries' ? 'active' : ''}`} onClick={() => setTab('enquiries')}>
            <PhoneIncoming size={14} /> Enquiries ({enquiries.length})
          </button>
        </div>
        <button type="button" className="btn btn-primary" onClick={() => setRegOpen(true)}>
          <UserPlus size={15} /> Register patient
        </button>
      </div>

      {tab === 'patients' && (
        <div className="chairside-grid">
          <div>
            <div style={{ display: 'flex', gap: 8, marginBottom: 10 }}>
              <div style={{ position: 'relative', flex: 1 }}>
                <Search size={14} style={{ position: 'absolute', left: 10, top: 11, color: 'var(--ink-muted)' }} />
                <input className="input" style={{ paddingLeft: 32 }} value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search name, phone, or patient #…" />
              </div>
            </div>
            <div className="table-wrap">
              <table className="cb-table">
                <thead>
                  <tr>
                    <th>ID</th>
                    <th>Patient</th>
                    <th>Phone</th>
                    <th>DOB</th>
                    <th>Flags</th>
                  </tr>
                </thead>
                <tbody>
                  {patients.map((p) => (
                    <tr key={p.id} onClick={() => inspectPatient(p.id)} style={{ cursor: 'pointer', background: selected?.patient.id === p.id ? 'var(--accent-indigo-soft)' : undefined }}>
                      <td className="mono">{p.patient_number}</td>
                      <td>
                        <strong>{p.full_name}</strong>
                        {p.guardian_name && <div className="text-muted" style={{ fontSize: 11.5 }}>Guardian: {p.guardian_name}</div>}
                      </td>
                      <td className="tabular">{p.phone}</td>
                      <td className="tabular">{formatDateIN(p.date_of_birth)}</td>
                      <td>
                        {p.has_medical_alert && (
                          <span className="badge badge-danger">
                            <AlertTriangle size={11} /> Alert
                          </span>
                        )}{' '}
                        {p.marketing_opt_out && (
                          <span className="badge badge-neutral">
                            <Ban size={11} /> Opt-out
                          </span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>

          <div className="panel">
            <div className="panel-header">
              <h3 className="panel-title"><UserRound size={14} /> Patient Identity &amp; Family</h3>
            </div>
            <div className="panel-body">
              {!selected ? (
                <div className="text-muted">Select a patient to view family links, shared-phone members, and privacy requests.</div>
              ) : (
                <>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 10 }}>
                    <div>
                      <strong style={{ fontSize: 15 }}>{selected.patient.full_name}</strong>
                      <div className="mono text-muted">{selected.patient.patient_number} · Phone {selected.patient.phone}</div>
                    </div>
                    {me.user.has_clinical_read && (
                      <button type="button" className="btn btn-sm btn-primary" onClick={() => onOpenChairside(selected.patient.id)}>
                        <Stethoscope size={13} /> Open chart
                      </button>
                    )}
                  </div>
                  <div className="summary-strip">
                    <div className="summary-cell">
                      <div className="summary-label"><Wallet size={12} /> Unallocated Advance</div>
                      <div className="summary-value">{formatINR(selected.financial_summary.unallocated_advance_paise)}</div>
                    </div>
                    <div className="summary-cell">
                      <div className="summary-label"><ReceiptIndianRupee size={12} /> Invoice Due</div>
                      <div className="summary-value">{formatINR(selected.financial_summary.outstanding_balance_paise)}</div>
                    </div>
                  </div>
                  <h4 style={{ fontSize: 12, textTransform: 'uppercase', color: 'var(--ink-muted)', marginBottom: 6 }}>
                    <Users size={13} style={{ verticalAlign: -2, marginRight: 4 }} />
                    Linked Family Members ({selected.family_links.length})
                  </h4>
                  {selected.family_links.length === 0 ? (
                    <div className="text-muted" style={{ fontSize: 12.5 }}>No linked family members.</div>
                  ) : (
                    selected.family_links.map((f) => (
                      <div key={f.related_patient_id} style={{ padding: '6px 0', borderBottom: '1px solid var(--rule-hairline)', fontSize: 12.5 }}>
                        <button type="button" className="btn btn-sm" style={{ border: 'none', padding: 0, background: 'transparent', color: 'var(--accent-indigo)', fontWeight: 600 }} onClick={() => inspectPatient(f.related_patient_id)}>
                          {f.full_name} ({f.patient_number})
                        </button>
                        {' · '}{f.relationship}{f.shares_phone ? ' · shares phone (distinct record)' : ''}
                      </div>
                    ))
                  )}
                </>
              )}
            </div>
          </div>
        </div>
      )}

      {tab === 'enquiries' && (
        <div className="table-wrap">
          <table className="cb-table">
            <thead>
              <tr><th>Name</th><th>Phone</th><th>Concern</th><th>Outcome</th><th>Status</th><th>Action</th></tr>
            </thead>
            <tbody>
              {enquiries.map((e) => (
                <tr key={e.id}>
                  <td><strong>{e.full_name}</strong></td>
                  <td className="tabular">{e.phone}</td>
                  <td>{e.concern_summary}</td>
                  <td>{e.call_outcome}{e.non_conversion_reason ? ` — ${e.non_conversion_reason}` : ''}</td>
                  <td><StatusBadge status={e.status} /></td>
                  <td>
                    {e.status !== 'converted' && (
                      <button type="button" className="btn btn-sm btn-primary" onClick={() => convertEnquiry(e.id)}>
                        <UserPlus size={12} /> Convert to patient
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {regOpen && (
        <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Register patient">
          <form className="cb-modal" onSubmit={submitRegister}>
            <div className="cb-modal-header">
              <strong className="cb-icon-title"><UserPlus size={15} /> Register patient</strong>
              <button type="button" className="btn btn-sm" onClick={() => setRegOpen(false)}><X size={14} /> Close</button>
            </div>
            <div className="cb-modal-body">
              <div className="field">
                <label>Full name (Unicode supported)</label>
                <input className="input" value={fullName} onChange={(e) => setFullName(e.target.value)} required />
              </div>
              <div className="form-row">
                <div className="field">
                  <label>Mobile number (shared phone allowed for family)</label>
                  <input className="input tabular" value={phone} onChange={(e) => checkDuplicates(e.target.value)} required />
                </div>
                <div className="field">
                  <label>Date of birth</label>
                  <input type="date" className="input" value={dob} onChange={(e) => setDob(e.target.value)} />
                </div>
              </div>
              {dups.length > 0 && (
                <div className="callout callout-warn">
                  <strong>Matching phone/name found ({dups.length}):</strong>
                  {dups.map((d) => (
                    <div key={d.id} style={{ fontSize: 12 }}>{d.full_name} ({d.patient_number}) — {d.phone}</div>
                  ))}
                  <div style={{ fontSize: 11.5, marginTop: 4 }}>Shared family phones are allowed; continuing creates a separate patient record with its own ID.</div>
                </div>
              )}
              <div className="form-row">
                <div className="field">
                  <label>Preferred language</label>
                  <select className="select" value={lang} onChange={(e) => setLang(e.target.value)}>
                    <option value="en">English</option>
                    <option value="hi">Hindi (हिन्दी)</option>
                    <option value="mr">Marathi (मराठी)</option>
                  </select>
                </div>
                <div className="field">
                  <label>Guardian name (if minor)</label>
                  <input className="input" value={guardian} onChange={(e) => setGuardian(e.target.value)} />
                </div>
              </div>
            </div>
            <div className="cb-modal-footer">
              <button type="button" className="btn" onClick={() => setRegOpen(false)}>Cancel</button>
              <button type="submit" className="btn btn-primary">Register patient</button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
