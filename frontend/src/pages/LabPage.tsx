import { useCallback, useEffect, useState } from 'react';
import { AlertTriangle, FlaskConical, GitBranch, PackageCheck, Plus, RotateCcw, X } from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import { formatDateIN, formatINR } from '../utils/format';
import { StatusBadge } from '../components/StatusBadge';
import { useToast } from '../components/Toast';
import type { PatientSummary } from '../types';

interface LabCase {
  id: string;
  case_number: string;
  patient_name: string;
  lab_name: string;
  tooth_fdi: string;
  prosthesis_type: string;
  material: string;
  shade: string;
  due_date: string;
  remake_count: number;
  lab_bill_paise: number;
  patient_fee_paise: number;
  margin_paise: number;
  status: string;
  overdue: boolean;
}

export function LabPage({ onTrace }: { onTrace: (type: string, id: string) => void }) {
  const { notify } = useToast();
  const [cases, setCases] = useState<LabCase[]>([]);
  const [patients, setPatients] = useState<PatientSummary[]>([]);
  const [labs, setLabs] = useState<{ id: string; name: string }[]>([]);
  const [open, setOpen] = useState(false);

  const [pid, setPid] = useState('');
  const [labId, setLabId] = useState('');
  const [tooth, setTooth] = useState('36');
  const [material, setMaterial] = useState('Monolithic Zirconia');
  const [shade, setShade] = useState('A2');
  const [dueDate, setDueDate] = useState('');
  const [labBill, setLabBill] = useState('2200');
  const [patFee, setPatFee] = useState('6000');

  const load = useCallback(async () => {
    try {
      const [c, p, s] = await Promise.all([
        apiRequest<{ cases: LabCase[] }>('/lab/cases'),
        apiRequest<{ patients: PatientSummary[] }>('/patients?limit=100'),
        apiRequest<{ laboratories: { id: string; name: string }[] }>('/setup/overview'),
      ]);
      setCases(c.cases);
      setPatients(p.patients);
      setLabs(s.laboratories);
      if (!pid && p.patients.length) setPid(p.patients[0].id);
      if (!labId && s.laboratories.length) setLabId(s.laboratories[0].id);
    } catch (e: unknown) {
      notify(e instanceof ApiClientError ? e.detail.message : 'Unable to load lab cases', 'error');
    }
  }, [pid, labId, notify]);

  useEffect(() => {
    load();
  }, [load]);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    try {
      const res = await apiRequest<{ case_number: string }>('/lab/cases', {
        method: 'POST',
        body: JSON.stringify({
          patient_id: pid,
          lab_id: labId,
          tooth_fdi: tooth,
          prosthesis_type: 'Full Coverage Crown',
          material,
          shade,
          due_date: dueDate,
          lab_bill_paise: Math.round(Number(labBill) * 100),
          patient_fee_paise: Math.round(Number(patFee) * 100),
        }),
      });
      notify(`Created lab case ${res.case_number}.`);
      setOpen(false);
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Failed to create lab case', 'error');
    }
  }

  async function updateStatus(id: string, status: string) {
    await apiRequest(`/lab/cases/${id}`, { method: 'PATCH', body: JSON.stringify({ status, remake_reason: status === 'remake' ? 'Margin adjustment requested' : '' }) });
    notify(`Lab case updated to ${status}.`);
    load();
  }

  const overdueCount = cases.filter((c) => c.overdue).length;

  return (
    <div>
      {overdueCount > 0 && (
        <div className="callout callout-danger cb-callout-row">
          <AlertTriangle size={14} />
          <span><strong>{overdueCount} overdue lab case(s)</strong> flagged before upcoming chair appointments.</span>
        </div>
      )}
      <div style={{ display: 'flex', justifyContent: 'flex-end', marginBottom: 12 }}>
        <button type="button" className="btn btn-primary" onClick={() => setOpen(true)}>
          <Plus size={14} /> Open lab case
        </button>
      </div>
      <div className="table-wrap">
        <table className="cb-table">
          <thead>
            <tr><th>Case #</th><th>Patient</th><th>Tooth</th><th>Lab / Material</th><th>Due Date</th><th className="text-right">Lab Bill</th><th className="text-right">Margin</th><th>Status</th><th>Actions</th></tr>
          </thead>
          <tbody>
            {cases.map((c) => {
              return (
                <tr key={c.id}>
                  <td className="mono">{c.case_number}</td>
                  <td>{c.patient_name}</td>
                  <td className="mono">{c.tooth_fdi}</td>
                  <td><div>{c.lab_name}</div><div className="text-muted" style={{ fontSize: 11.5 }}>{c.material} · Shade {c.shade}</div></td>
                  <td className="tabular">{formatDateIN(c.due_date)}</td>
                  <td className="text-right tabular">{formatINR(c.lab_bill_paise)}</td>
                  <td className="text-right tabular" style={{ fontWeight: 600 }}>{formatINR(c.margin_paise)}</td>
                  <td><StatusBadge status={c.overdue ? 'overdue' : c.status} /></td>
                  <td style={{ display: 'flex', gap: 4, flexWrap: 'wrap' }}>
                    {c.status !== 'received' && <button type="button" className="btn btn-sm" onClick={() => updateStatus(c.id, 'received')}><PackageCheck size={12} /> Mark received</button>}
                    {c.status !== 'received' && <button type="button" className="btn btn-sm" onClick={() => updateStatus(c.id, 'remake')}><RotateCcw size={12} /> Remake</button>}
                    <button type="button" className="btn btn-sm" onClick={() => onTrace('lab_case', c.id)}><GitBranch size={12} /> Trace</button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      {open && (
        <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Open lab case">
          <form className="cb-modal" onSubmit={submit}>
            <div className="cb-modal-header">
              <strong className="cb-icon-title"><FlaskConical size={15} /> Open Dental Lab Case</strong>
              <button type="button" className="btn btn-sm" onClick={() => setOpen(false)}><X size={14} /> Close</button>
            </div>
            <div className="cb-modal-body">
              <div className="field"><label>Patient</label><select className="select" value={pid} onChange={(e) => setPid(e.target.value)}>{patients.map((p) => <option key={p.id} value={p.id}>{p.full_name}</option>)}</select></div>
              <div className="field"><label>Laboratory</label><select className="select" value={labId} onChange={(e) => setLabId(e.target.value)}>{labs.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}</select></div>
              <div className="form-row-3">
                <div className="field"><label>Tooth (FDI)</label><input className="input mono" value={tooth} onChange={(e) => setTooth(e.target.value)} required /></div>
                <div className="field"><label>Shade</label><input className="input" value={shade} onChange={(e) => setShade(e.target.value)} /></div>
                <div className="field"><label>Due date</label><input type="date" className="input" value={dueDate} onChange={(e) => setDueDate(e.target.value)} required /></div>
              </div>
              <div className="field"><label>Material</label><input className="input" value={material} onChange={(e) => setMaterial(e.target.value)} required /></div>
              <div className="form-row">
                <div className="field"><label>Lab bill (₹)</label><input className="input tabular" value={labBill} onChange={(e) => setLabBill(e.target.value)} /></div>
                <div className="field"><label>Patient fee (₹)</label><input className="input tabular" value={patFee} onChange={(e) => setPatFee(e.target.value)} /></div>
              </div>
            </div>
            <div className="cb-modal-footer"><button type="button" className="btn" onClick={() => setOpen(false)}>Cancel</button><button type="submit" className="btn btn-primary">Create case</button></div>
          </form>
        </div>
      )}
    </div>
  );
}
