import { useCallback, useEffect, useState } from 'react';
import {
  Activity,
  AlertTriangle,
  Check,
  CheckCircle2,
  ClipboardList,
  FileSignature,
  FileText,
  GitBranch,
  HeartPulse,
  HelpCircle,
  Info,
  Lock,
  Paperclip,
  Pencil,
  Plus,
  Printer,
  Save,
  ShieldAlert,
  ShieldCheck,
  Smile,
  UserRound,
  X,
} from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import { ToothMiniIcon } from '../components/DentalChairIcon';
import { Odontogram } from '../components/Odontogram';
import { StatusBadge } from '../components/StatusBadge';
import { useToast } from '../components/Toast';
import type { MeResponse, PatientSummary, ToothFinding } from '../types';
import { formatDateIN, formatINR, parseINRToPaise } from '../utils/format';

interface ChartResponse {
  medical_history: {
    id: string;
    allergies_status: string;
    allergies_detail: string;
    medications_status: string;
    medications_detail: string;
    conditions_status: string;
    conditions_detail: string;
    alerts_text: string;
    dental_history: string;
    recorded_date: string;
    confirmed_at?: string | null;
  } | null;
  findings: ToothFinding[];
  notes: {
    id: string;
    note_type: string;
    parent_note_id?: string | null;
    addendum_reason: string;
    visit_date: string;
    presenting_concern: string;
    diagnosis_text: string;
    procedure_notes: string;
    review_instructions: string;
    teeth_involved: string;
    author_name: string;
    status: string;
    signed_at?: string | null;
    attestation_text: string;
    content_hash: string;
  }[];
}

interface PlanItem {
  id: string;
  stage_label: string;
  procedure_code: string;
  procedure_name: string;
  tooth_fdi: string;
  surfaces: string;
  line_total_paise: number;
  acceptance_status: string;
  work_status: string;
  completed_note_id?: string | null;
  billed_invoice_item_id?: string | null;
}

interface Plan {
  id: string;
  plan_number: string;
  title: string;
  plan_version: number;
  status: string;
  estimate_total_paise: number;
  accepted_total_paise: number;
  still_planned_unbilled_paise: number;
  has_current_version_consent: boolean;
  items: PlanItem[];
  consents: { id: string; plan_version: number; template_title: string; signer_name: string; signer_relation: string; status: string; recorded_at: string }[];
}

export function ChairsidePage({
  me,
  initialPatientId,
  appointmentId,
  onTrace,
}: {
  me: MeResponse;
  initialPatientId?: string;
  appointmentId?: string;
  onTrace: (type: string, id: string) => void;
}) {
  const { notify } = useToast();
  const [patients, setPatients] = useState<PatientSummary[]>([]);
  const [patientId, setPatientId] = useState(initialPatientId || '');
  const [patientDetail, setPatientDetail] = useState<{
    patient: PatientSummary & { clinical_alert_text?: string; date_of_birth?: string };
    financial_summary: { unallocated_advance_paise: number; outstanding_balance_paise: number };
  } | null>(null);
  const [chart, setChart] = useState<ChartResponse | null>(null);
  const [plans, setPlans] = useState<Plan[]>([]);
  const [docs, setDocs] = useState<{
    attachments: { id: string; tooth_fdi: string; category: string; original_filename: string; description: string; is_demo_synthetic: boolean; sha256_hash: string }[];
    clinical_documents: { id: string; doc_number: string; doc_type: string; title: string; body_text: string; author_name: string; author_reg: string; status: string }[];
  } | null>(null);
  const [perioCharts, setPerioCharts] = useState<{ id: string; chart_date: string; examiner_name: string; notes: string; entries: { tooth: string; pd_mm: (number | null)[]; bop: boolean[]; mobility: number }[] }[]>([]);
  const [orthoCases, setOrthoCases] = useState<{ id: string; appliance_type: string; total_stages: number; current_stage: number; status: string; stages: { id: string; stage_number: number; stage_label: string; status: string }[] }[]>([]);

  const [tab, setTab] = useState<'odontogram' | 'plans' | 'notes' | 'docs' | 'history' | 'perio' | 'ortho'>('odontogram');
  const [selectedTooth, setSelectedTooth] = useState('36');
  const [selectedSurfaces, setSelectedSurfaces] = useState<string[]>(['O']);

  // Drafts — switching patient warns when dirty!
  const [findingLabel, setFindingLabel] = useState('');
  const [findingCategory, setFindingCategory] = useState<ToothFinding['category']>('finding');
  const [findingNotes, setFindingNotes] = useState('');

  const [noteDiagnosis, setNoteDiagnosis] = useState('');
  const [noteProcedure, setNoteProcedure] = useState('');
  const [noteReview, setNoteReview] = useState('');
  const [notePlanItemId, setNotePlanItemId] = useState('');

  const [addendumFor, setAddendumFor] = useState<string | null>(null);
  const [addendumReason, setAddendumReason] = useState('');
  const [addendumText, setAddendumText] = useState('');

  // Quick two-stage plan builder
  const [planOpen, setPlanOpen] = useState(false);
  const [planTitle, setPlanTitle] = useState('Root Canal Therapy — Two Stage');
  const [stage1Fee, setStage1Fee] = useState('2000');
  const [stage2Fee, setStage2Fee] = useState('4000');

  // Consent modal
  const [consentPlan, setConsentPlan] = useState<Plan | null>(null);
  const [signerName, setSignerName] = useState('');
  const [signerRel, setSignerRel] = useState('self');
  const [guardianChecked, setGuardianChecked] = useState(false);

  // Rx / Letter draft
  const [docType, setDocType] = useState<'prescription' | 'referral' | 'visit_summary'>('prescription');
  const [docTitle, setDocTitle] = useState('Visit Summary & Instructions');
  const [docBody, setDocBody] = useState('');

  // Perio quick entry
  const [perioTooth, setPerioTooth] = useState('36');
  const [perioPD, setPerioPD] = useState('3,2,3,3,2,3');

  const isDirty = Boolean(findingLabel.trim() || findingNotes.trim() || noteDiagnosis.trim() || noteProcedure.trim());

  const loadPatients = useCallback(async () => {
    const res = await apiRequest<{ patients: PatientSummary[] }>('/patients?limit=200');
    setPatients(res.patients);
    if (!patientId && res.patients.length > 0) {
      setPatientId(initialPatientId || res.patients[0].id);
    }
  }, [initialPatientId, patientId]);

  useEffect(() => {
    loadPatients().catch(() => {});
  }, [loadPatients]);

  const loadPatientData = useCallback(async (pid: string) => {
    if (!pid) return;
    try {
      const [pd, ch, pl, dc] = await Promise.all([
        apiRequest<typeof patientDetail>(`/patients/${pid}`),
        apiRequest<ChartResponse>(`/clinical/patients/${pid}/chart`),
        apiRequest<{ plans: Plan[] }>(`/treatment/patients/${pid}/plans`),
        apiRequest<typeof docs>(`/documents/patients/${pid}`),
      ]);
      setPatientDetail(pd);
      setChart(ch);
      setPlans(pl.plans);
      setDocs(dc);
      setSignerName(pd?.patient.full_name || '');
      if (me.enabled_modules.includes('perio_charting')) {
        apiRequest<{ charts: typeof perioCharts }>(`/perio/patients/${pid}`).then((r) => setPerioCharts(r.charts)).catch(() => {});
      }
      if (me.enabled_modules.includes('orthodontics')) {
        apiRequest<{ cases: typeof orthoCases }>(`/ortho/patients/${pid}`).then((r) => setOrthoCases(r.cases)).catch(() => {});
      }
    } catch (e: unknown) {
      notify(e instanceof ApiClientError ? e.detail.message : 'Unable to load chart', 'error');
    }
  }, [me.enabled_modules, notify]);

  useEffect(() => {
    if (patientId) loadPatientData(patientId);
  }, [patientId, loadPatientData]);

  function handlePatientChange(nextId: string) {
    if (nextId === patientId) return;
    if (isDirty) {
      const ok = window.confirm('You have an unsaved clinical finding or note draft for the current patient. Discard draft and switch patient?');
      if (!ok) return;
    }
    setFindingLabel('');
    setFindingNotes('');
    setNoteDiagnosis('');
    setNoteProcedure('');
    setNoteReview('');
    setPatientId(nextId);
  }

  function toggleSurface(s: string) {
    if (s === 'WHOLE') {
      setSelectedSurfaces(['WHOLE']);
      return;
    }
    setSelectedSurfaces((prev) => {
      const clean = prev.filter((x) => x !== 'WHOLE');
      if (clean.includes(s)) {
        const next = clean.filter((x) => x !== s);
        return next.length ? next : ['WHOLE'];
      }
      return [...clean, s];
    });
  }

  async function saveFinding(e: React.FormEvent) {
    e.preventDefault();
    try {
      await apiRequest(`/clinical/patients/${patientId}/findings`, {
        method: 'POST',
        body: JSON.stringify({
          appointment_id: appointmentId,
          tooth_fdi: selectedTooth,
          surfaces: selectedSurfaces.join(','),
          category: findingCategory,
          condition_code: findingCategory,
          condition_label: findingLabel,
          notes: findingNotes,
        }),
      });
      notify(`Saved finding on tooth ${selectedTooth} (${selectedSurfaces.join(',')}).`);
      setFindingLabel('');
      setFindingNotes('');
      loadPatientData(patientId);
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Could not save finding', 'error');
    }
  }

  async function saveNote(signNow: boolean) {
    try {
      await apiRequest(`/clinical/patients/${patientId}/notes`, {
        method: 'POST',
        body: JSON.stringify({
          appointment_id: appointmentId,
          note_type: notePlanItemId ? 'procedure' : 'progress',
          diagnosis_text: noteDiagnosis,
          procedure_notes: noteProcedure,
          review_instructions: noteReview,
          teeth_involved: selectedTooth,
          sign_immediately: signNow,
          linked_plan_item_id: notePlanItemId || undefined,
        }),
      });
      notify(signNow ? 'Note signed (immutable practitioner attestation).' : 'Draft saved.');
      setNoteDiagnosis('');
      setNoteProcedure('');
      setNoteReview('');
      setNotePlanItemId('');
      loadPatientData(patientId);
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Could not save note', 'error');
    }
  }

  async function submitAddendum(e: React.FormEvent) {
    e.preventDefault();
    if (!addendumFor) return;
    try {
      await apiRequest(`/clinical/notes/${addendumFor}/addendum`, {
        method: 'POST',
        body: JSON.stringify({ addendum_reason: addendumReason, procedure_notes: addendumText }),
      });
      notify('Linked signed addendum saved. Original note preserved intact.');
      setAddendumFor(null);
      setAddendumReason('');
      setAddendumText('');
      loadPatientData(patientId);
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Could not add addendum', 'error');
    }
  }

  async function createPlan(e: React.FormEvent) {
    e.preventDefault();
    const s1 = parseINRToPaise(stage1Fee) ?? 0;
    const s2 = parseINRToPaise(stage2Fee) ?? 0;
    try {
      await apiRequest(`/treatment/patients/${patientId}/plans`, {
        method: 'POST',
        body: JSON.stringify({
          title: planTitle,
          items: [
            { stage_label: 'Stage 1', procedure_code: 'RCT01', procedure_name: 'RCT Stage 1 (Access & BMP)', tooth_fdi: selectedTooth, surfaces: selectedSurfaces.join(','), unit_fee_paise: s1 },
            { stage_label: 'Stage 2', procedure_code: 'RCT02', procedure_name: 'RCT Stage 2 (Obturation)', tooth_fdi: selectedTooth, surfaces: 'WHOLE', unit_fee_paise: s2 },
          ],
        }),
      });
      notify('Created treatment plan estimate (does not change billed revenue).');
      setPlanOpen(false);
      loadPatientData(patientId);
      setTab('plans');
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Failed to create plan', 'error');
    }
  }

  async function decideItem(itemId: string, decision: 'accepted' | 'refused') {
    await apiRequest(`/treatment/items/${itemId}/decide`, { method: 'POST', body: JSON.stringify({ acceptance_status: decision }) });
    notify(`Item marked ${decision}.`);
    loadPatientData(patientId);
  }

  async function submitConsent(e: React.FormEvent) {
    e.preventDefault();
    if (!consentPlan) return;
    try {
      await apiRequest(`/treatment/plans/${consentPlan.id}/consent`, {
        method: 'POST',
        body: JSON.stringify({
          template_title: 'Informed Treatment Consent',
          template_version: 'v1.0',
          consent_text_snapshot: `Informed consent captured for ${consentPlan.plan_number} v${consentPlan.plan_version}. Risks, alternatives and estimated fees explained in plain language.`,
          signer_name: signerName,
          signer_relation: signerRel,
          guardian_authority_verified: signerRel === 'self' ? true : guardianChecked,
        }),
      });
      notify(`Informed consent linked to ${consentPlan.plan_number} v${consentPlan.plan_version}.`);
      setConsentPlan(null);
      loadPatientData(patientId);
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Consent validation failed', 'error');
    }
  }

  async function submitClinicalDoc(e: React.FormEvent) {
    e.preventDefault();
    try {
      await apiRequest(`/documents/patients/${patientId}/clinical-doc`, {
        method: 'POST',
        body: JSON.stringify({ doc_type: docType, title: docTitle, body_text: docBody, sign_now: true }),
      });
      notify('Clinical document created and signed.');
      setDocBody('');
      loadPatientData(patientId);
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Could not save document', 'error');
    }
  }

  async function savePerio(e: React.FormEvent) {
    e.preventDefault();
    const nums = perioPD.split(',').map((s) => (s.trim() === '' ? null : parseInt(s.trim(), 10)));
    try {
      await apiRequest(`/perio/patients/${patientId}`, {
        method: 'POST',
        body: JSON.stringify({
          unit: 'mm',
          notes: 'Clinician-entered six-site probing depth (no automated diagnosis).',
          entries: [{ tooth: perioTooth, pd_mm: nums, rec_mm: [0, 0, 0, 0, 0, 0], bop: [false, false, false, false, false, false], mobility: 0 }],
        }),
      });
      notify('Periodontal chart saved.');
      loadPatientData(patientId);
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Perio validation error', 'error');
    }
  }

  const toothFindings = (chart?.findings || []).filter(
    (f) => f.tooth_fdi.split(',').map((t) => t.trim()).includes(selectedTooth) || selectedTooth === 'NONE',
  );

  return (
    <div>
      {/* Persistent Patient Identity Strip (preserved across every tab!) */}
      <div className="patient-strip">
        <div style={{ display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
          <div>
            <label htmlFor="cs-patient-select" className="text-muted cb-meta-item" style={{ fontSize: 11, fontWeight: 600, textTransform: 'uppercase', gap: 4 }}>
              <UserRound size={11} /> Active Patient
            </label>
            <select
              id="cs-patient-select"
              className="select"
              style={{ minWidth: 250, fontWeight: 600 }}
              value={patientId}
              onChange={(e) => handlePatientChange(e.target.value)}
            >
              {patients.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.full_name} ({p.patient_number})
                </option>
              ))}
            </select>
          </div>
          {patientDetail && (
            <div style={{ fontSize: 12.5 }}>
              <div>
                <strong>{patientDetail.patient.full_name}</strong> · <span className="mono">{patientDetail.patient.patient_number}</span>
                {' · '}{patientDetail.patient.sex}{' · '}DOB: {formatDateIN(patientDetail.patient.date_of_birth)}
              </div>
              <div className="text-muted">
                Advance credit: <strong className="tabular">{formatINR(patientDetail.financial_summary.unallocated_advance_paise)}</strong>
                {' · '}Invoice due: <strong className="tabular">{formatINR(patientDetail.financial_summary.outstanding_balance_paise)}</strong>
              </div>
            </div>
          )}
        </div>

        <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
          {isDirty && <span className="badge badge-warn"><Pencil size={11} /> Unsaved draft</span>}
          {chart?.medical_history?.allergies_status === 'present' ? (
            <span className="badge badge-danger">
              <AlertTriangle size={12} /> Allergy: {chart.medical_history.allergies_detail}
            </span>
          ) : chart?.medical_history?.allergies_status === 'none_reported' ? (
            <span className="badge badge-ok"><ShieldCheck size={12} /> No allergies reported</span>
          ) : (
            <span className="badge badge-warn"><HelpCircle size={12} /> Allergies unknown</span>
          )}
        </div>
      </div>

      {/* Tabs */}
      <div className="tabs" role="tablist">
        <button type="button" className={`tab-btn ${tab === 'odontogram' ? 'active' : ''}`} onClick={() => setTab('odontogram')}>
          <ToothMiniIcon size={14} /> Odontogram &amp; Tooth
        </button>
        <button type="button" className={`tab-btn ${tab === 'plans' ? 'active' : ''}`} onClick={() => setTab('plans')}>
          <ClipboardList size={14} /> Treatment Plans ({plans.length})
        </button>
        <button type="button" className={`tab-btn ${tab === 'notes' ? 'active' : ''}`} onClick={() => setTab('notes')}>
          <FileSignature size={14} /> Clinical Notes ({chart?.notes.length || 0})
        </button>
        <button type="button" className={`tab-btn ${tab === 'docs' ? 'active' : ''}`} onClick={() => setTab('docs')}>
          <Paperclip size={14} /> Files &amp; Rx
        </button>
        <button type="button" className={`tab-btn ${tab === 'history' ? 'active' : ''}`} onClick={() => setTab('history')}>
          <HeartPulse size={14} /> Medical History
        </button>
        {me.enabled_modules.includes('perio_charting') && (
          <button type="button" className={`tab-btn ${tab === 'perio' ? 'active' : ''}`} onClick={() => setTab('perio')}>
            <Activity size={14} /> Perio Chart
          </button>
        )}
        {me.enabled_modules.includes('orthodontics') && (
          <button type="button" className={`tab-btn ${tab === 'ortho' ? 'active' : ''}`} onClick={() => setTab('ortho')}>
            <Smile size={14} /> Ortho Tracking
          </button>
        )}
      </div>

      {/* 1. Odontogram + Adjacent Tooth Editor */}
      {tab === 'odontogram' && (
        <div className="chairside-grid">
          <Odontogram
            findings={chart?.findings || []}
            selectedTooth={selectedTooth}
            onSelectTooth={setSelectedTooth}
            selectedSurfaces={selectedSurfaces}
            onToggleSurface={toggleSurface}
          />

          <div className="panel">
            <div className="panel-header">
              <h3 className="panel-title"><ToothMiniIcon size={14} /> Tooth {selectedTooth} — Findings &amp; Editor</h3>
              <button type="button" className="btn btn-sm btn-primary" onClick={() => setPlanOpen(true)}>
                <Plus size={13} /> New plan
              </button>
            </div>
            <div className="panel-body">
              <h4 style={{ margin: '0 0 6px', fontSize: 12, textTransform: 'uppercase', color: 'var(--ink-muted)' }}>
                History on Tooth {selectedTooth} ({toothFindings.length})
              </h4>
              <div style={{ marginBottom: 14, maxHeight: 190, overflowY: 'auto', border: '1px solid var(--rule-hairline)', borderRadius: 4 }}>
                {toothFindings.length === 0 ? (
                  <div className="text-muted" style={{ padding: 10, fontSize: 12.5 }}>No findings recorded on tooth {selectedTooth}.</div>
                ) : (
                  toothFindings.map((f) => (
                    <div key={f.id} style={{ padding: '7px 10px', borderBottom: '1px solid var(--rule-hairline)', fontSize: 12.5 }}>
                      <div style={{ display: 'flex', justifyContent: 'space-between', gap: 6 }}>
                        <strong>{f.condition_label}</strong>
                        <span className="badge badge-neutral">{f.category}</span>
                      </div>
                      <div className="text-muted" style={{ fontSize: 11.5 }}>
                        Surfaces: {f.surfaces} · {formatDateIN(f.recorded_date)} · {f.recorded_by_name}
                      </div>
                      {f.notes && <div style={{ fontSize: 12, marginTop: 2 }}>{f.notes}</div>}
                    </div>
                  ))
                )}
              </div>

              {me.user.has_clinical_write ? (
                <form onSubmit={saveFinding}>
                  <div className="form-row">
                    <div className="field">
                      <label htmlFor="tf-cat">Category</label>
                      <select id="tf-cat" className="select" value={findingCategory} onChange={(e) => setFindingCategory(e.target.value as ToothFinding['category'])}>
                        <option value="finding">Finding</option>
                        <option value="existing">Existing work</option>
                        <option value="proposed">Proposed</option>
                        <option value="completed">Completed</option>
                        <option value="watch">Watch</option>
                        <option value="missing">Missing</option>
                      </select>
                    </div>
                    <div className="field">
                      <label htmlFor="tf-surf">Surfaces</label>
                      <input id="tf-surf" className="input mono" value={selectedSurfaces.join(',')} readOnly />
                    </div>
                  </div>
                  <div className="field">
                    <label htmlFor="tf-label">Clinician-entered finding</label>
                    <input id="tf-label" className="input" value={findingLabel} onChange={(e) => setFindingLabel(e.target.value)} placeholder="e.g. Deep occlusal caries" required />
                  </div>
                  <div className="field">
                    <label htmlFor="tf-notes">Notes</label>
                    <textarea id="tf-notes" className="textarea" value={findingNotes} onChange={(e) => setFindingNotes(e.target.value)} placeholder="Optional clinical observations" />
                  </div>
                  <button type="submit" className="btn btn-primary btn-touch" style={{ width: '100%' }}>
                    <Save size={15} /> Save finding on tooth {selectedTooth}
                  </button>
                </form>
              ) : (
                <div className="callout">
                  <Lock size={13} style={{ verticalAlign: -2, marginRight: 5 }} /> Read-only view for assistant role. Dentists record findings.
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* 2. Treatment Plans & Exact-Version Consent */}
      {tab === 'plans' && (
        <div>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 12 }}>
            <div className="text-muted" style={{ fontSize: 12.5 }}>
              Accepted estimates do <strong>not</strong> count as earned revenue until completed and billed.
            </div>
            {me.user.has_clinical_write && (
              <button type="button" className="btn btn-primary" onClick={() => setPlanOpen(true)}>
                <Plus size={14} /> Create treatment plan
              </button>
            )}
          </div>
          {plans.length === 0 && <div className="panel panel-body text-muted">No treatment plans created for this patient yet.</div>}
          {plans.map((plan) => (
            <div key={plan.id} className="panel" style={{ marginBottom: 14 }}>
              <div className="panel-header" style={{ flexWrap: 'wrap' }}>
                <div>
                  <strong className="mono">{plan.plan_number} (v{plan.plan_version})</strong> — {plan.title}
                  <div className="text-muted" style={{ fontSize: 12 }}>
                    Estimate: <strong className="tabular">{formatINR(plan.estimate_total_paise)}</strong>
                    {' · '}Accepted: <strong className="tabular">{formatINR(plan.accepted_total_paise)}</strong>
                    {' · '}Still planned/unbilled: <strong className="tabular">{formatINR(plan.still_planned_unbilled_paise)}</strong>
                  </div>
                </div>
                <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                  {plan.has_current_version_consent ? (
                    <span className="badge badge-ok"><CheckCircle2 size={12} /> Consent v{plan.plan_version} active</span>
                  ) : (
                    <button type="button" className="btn btn-sm btn-primary" onClick={() => setConsentPlan(plan)}>
                      <ShieldCheck size={12} /> Capture consent v{plan.plan_version}
                    </button>
                  )}
                  <button type="button" className="btn btn-sm" onClick={() => onTrace('treatment_plan', plan.id)}>
                    <GitBranch size={12} /> Trace
                  </button>
                </div>
              </div>
              <div className="table-wrap" style={{ border: 'none', borderRadius: 0 }}>
                <table className="cb-table">
                  <thead>
                    <tr>
                      <th>Stage</th>
                      <th>Procedure</th>
                      <th>Tooth</th>
                      <th className="text-right">Fee</th>
                      <th>Decision</th>
                      <th>Work</th>
                    </tr>
                  </thead>
                  <tbody>
                    {plan.items.map((item) => {
                      return (
                        <tr key={item.id}>
                          <td>{item.stage_label}</td>
                          <td>{item.procedure_name}</td>
                          <td className="mono">{item.tooth_fdi}</td>
                          <td className="text-right tabular">{formatINR(item.line_total_paise)}</td>
                          <td>
                            <StatusBadge status={item.acceptance_status} />
                            {item.acceptance_status === 'proposed' && me.user.has_clinical_write && (
                              <span style={{ marginLeft: 6, display: 'inline-flex', gap: 4 }}>
                                <button type="button" className="btn btn-sm" onClick={() => decideItem(item.id, 'accepted')}><Check size={11} /> Accept</button>
                                <button type="button" className="btn btn-sm" onClick={() => decideItem(item.id, 'refused')}><X size={11} /> Refuse</button>
                              </span>
                            )}
                          </td>
                          <td>
                            <StatusBadge status={item.work_status} />
                            {item.billed_invoice_item_id && <span className="badge badge-info" style={{ marginLeft: 4 }}>Billed</span>}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* 3. Clinical Notes & Immutable Signing / Addenda */}
      {tab === 'notes' && (
        <div className="chairside-grid">
          <div className="panel">
            <div className="panel-header">
              <h3 className="panel-title"><FileSignature size={14} /> Signed Records &amp; Drafts</h3>
            </div>
            <div className="panel-body">
              <div className="callout callout-info cb-callout-row" style={{ fontSize: 12 }}>
                <Info size={14} />
                <span>In-app attestation only — not a certified digital signature under the IT Act. Signed notes are immutable; corrections use linked signed addenda.</span>
              </div>
              {chart?.notes.map((n) => (
                <div key={n.id} style={{ border: '1px solid var(--rule-hairline)', borderRadius: 4, padding: 12, marginBottom: 10 }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                    <div>
                      <strong>{n.note_type === 'addendum' ? '↳ Linked Signed Addendum' : `${n.note_type.toUpperCase()} Note`}</strong>
                      {' · '}Tooth <span className="mono">{n.teeth_involved}</span> · {formatDateIN(n.visit_date)}
                    </div>
                    <div style={{ display: 'flex', gap: 5 }}>
                      <StatusBadge
                        status={n.status === 'signed' ? 'signed' : 'draft'}
                        label={n.status === 'signed' ? 'Signed (Immutable)' : 'Draft'}
                      />
                      <button type="button" className="btn btn-sm" onClick={() => onTrace('clinical_note', n.id)}>
                        <GitBranch size={12} /> Trace
                      </button>
                      {n.status === 'signed' && me.user.has_signing_rights && n.note_type !== 'addendum' && (
                        <button type="button" className="btn btn-sm" onClick={() => setAddendumFor(n.id)}>
                          <Plus size={12} /> Addendum
                        </button>
                      )}
                    </div>
                  </div>
                  {n.addendum_reason && <div style={{ fontSize: 12, fontWeight: 600, marginTop: 4 }}>Reason: {n.addendum_reason}</div>}
                  {n.diagnosis_text && <div style={{ fontSize: 12.5, marginTop: 4 }}><strong>Diagnosis (clinician-entered):</strong> {n.diagnosis_text}</div>}
                  <div style={{ fontSize: 13, marginTop: 4 }}>{n.procedure_notes}</div>
                  <div className="text-muted" style={{ fontSize: 11.5, marginTop: 6 }}>
                    Author: {n.author_name}{n.content_hash ? ` · Hash: ${n.content_hash.slice(0, 12)}…` : ''}
                  </div>
                </div>
              ))}
            </div>
          </div>

          {me.user.has_clinical_write && (
            <div className="panel">
              <div className="panel-header"><h3 className="panel-title"><Pencil size={14} /> New Clinical Note (Tooth {selectedTooth})</h3></div>
              <div className="panel-body">
                <div className="field">
                  <label htmlFor="nt-stage">Link accepted plan stage (optional)</label>
                  <select id="nt-stage" className="select" value={notePlanItemId} onChange={(e) => setNotePlanItemId(e.target.value)}>
                    <option value="">None</option>
                    {plans.flatMap((p) => p.items.filter((i) => i.acceptance_status === 'accepted' && i.work_status !== 'completed')).map((i) => (
                      <option key={i.id} value={i.id}>{i.stage_label}: {i.procedure_name} (Tooth {i.tooth_fdi})</option>
                    ))}
                  </select>
                </div>
                <div className="field">
                  <label htmlFor="nt-dx">Clinician-entered diagnosis</label>
                  <input id="nt-dx" className="input" value={noteDiagnosis} onChange={(e) => setNoteDiagnosis(e.target.value)} placeholder="No automated diagnosis generated" />
                </div>
                <div className="field">
                  <label htmlFor="nt-proc">Procedure notes</label>
                  <textarea id="nt-proc" className="textarea" value={noteProcedure} onChange={(e) => setNoteProcedure(e.target.value)} placeholder="Document procedure performed…" />
                </div>
                <div className="field">
                  <label htmlFor="nt-rev">Review &amp; instructions</label>
                  <input id="nt-rev" className="input" value={noteReview} onChange={(e) => setNoteReview(e.target.value)} />
                </div>
                <div style={{ display: 'flex', gap: 8 }}>
                  <button type="button" className="btn" onClick={() => saveNote(false)}><Save size={14} /> Save draft</button>
                  {me.user.has_signing_rights && (
                    <button type="button" className="btn btn-primary" onClick={() => saveNote(true)}>
                      <FileSignature size={14} /> Sign &amp; lock note
                    </button>
                  )}
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {/* 4. Protected Attachments & Practitioner-authored Rx / Letters */}
      {tab === 'docs' && (
        <div className="chairside-grid">
          <div className="panel">
            <div className="panel-header"><h3 className="panel-title"><Paperclip size={14} /> Protected Files (Non-diagnostic demo samples)</h3></div>
            <div className="panel-body">
              {docs?.attachments.map((a) => (
                <div key={a.id} style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '8px 0', borderBottom: '1px solid var(--rule-hairline)' }}>
                  <div>
                    <strong><FileText size={13} style={{ verticalAlign: -2, marginRight: 5 }} />{a.original_filename}</strong>
                    <div className="text-muted" style={{ fontSize: 11.5 }}>
                      {a.category} · Tooth {a.tooth_fdi || '—'} · SHA-256: {a.sha256_hash.slice(0, 12)}…
                    </div>
                  </div>
                  <a className="btn btn-sm" href={`/api/v1/documents/${a.id}/download`} target="_blank" rel="noreferrer">Open</a>
                </div>
              ))}
              {(!docs || docs.attachments.length === 0) && <div className="text-muted">No protected files uploaded for this patient.</div>}
            </div>
          </div>

          <div className="panel">
            <div className="panel-header"><h3 className="panel-title"><FileText size={14} /> Prescriptions, Referrals &amp; Visit Summaries</h3></div>
            <div className="panel-body">
              {docs?.clinical_documents.map((d) => (
                <div key={d.id} style={{ borderBottom: '1px solid var(--rule-hairline)', padding: '8px 0' }}>
                  <strong>{d.doc_number} — {d.title}</strong>
                  <div className="text-muted" style={{ fontSize: 12 }}>
                    {d.doc_type} · {d.author_name} ({d.author_reg}) · {d.status}
                  </div>
                  <div style={{ fontSize: 12.5, marginTop: 4 }}>{d.body_text}</div>
                </div>
              ))}
              {me.user.has_clinical_write && (
                <form onSubmit={submitClinicalDoc} style={{ marginTop: 12 }}>
                  <div className="form-row">
                    <div className="field">
                      <label>Type</label>
                      <select className="select" value={docType} onChange={(e) => setDocType(e.target.value as typeof docType)}>
                        <option value="prescription">Prescription (practitioner-authored)</option>
                        <option value="referral">Referral Letter</option>
                        <option value="visit_summary">Visit Summary</option>
                      </select>
                    </div>
                    <div className="field">
                      <label>Title</label>
                      <input className="input" value={docTitle} onChange={(e) => setDocTitle(e.target.value)} required />
                    </div>
                  </div>
                  <div className="field">
                    <label>Content (no automated dosage suggestions)</label>
                    <textarea className="textarea" value={docBody} onChange={(e) => setDocBody(e.target.value)} required />
                  </div>
                  <button type="submit" className="btn btn-primary btn-sm"><FileSignature size={13} /> Sign &amp; issue document</button>
                </form>
              )}
            </div>
          </div>
        </div>
      )}

      {/* 5. Medical History */}
      {tab === 'history' && chart?.medical_history && (
        <div className="panel panel-body">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))', gap: 14 }}>
            <div>
              <div className="summary-label">Allergies Status</div>
              <div style={{ fontWeight: 600, marginTop: 4 }}>{chart.medical_history.allergies_status.replace('_', ' ')}</div>
              <div>{chart.medical_history.allergies_detail || '—'}</div>
            </div>
            <div>
              <div className="summary-label">Medications Status</div>
              <div style={{ fontWeight: 600, marginTop: 4 }}>{chart.medical_history.medications_status.replace('_', ' ')}</div>
              <div>{chart.medical_history.medications_detail || '—'}</div>
            </div>
            <div>
              <div className="summary-label">Medical Conditions</div>
              <div style={{ fontWeight: 600, marginTop: 4 }}>{chart.medical_history.conditions_status.replace('_', ' ')}</div>
              <div>{chart.medical_history.conditions_detail || '—'}</div>
            </div>
          </div>
          {chart.medical_history.alerts_text && (
            <div className="callout callout-danger" style={{ marginTop: 14 }}>
              <ShieldAlert size={14} style={{ verticalAlign: -2, marginRight: 6 }} />
              {chart.medical_history.alerts_text}
            </div>
          )}
        </div>
      )}

      {/* 6. Periodontal Chart (Paid module) */}
      {tab === 'perio' && (
        <div className="panel panel-body">
          <p className="text-muted" style={{ marginTop: 0 }}>
            Clinician-entered six-site probing depth in mm. No automated periodontal diagnosis is generated.
          </p>
          {me.user.has_clinical_write && (
            <form onSubmit={savePerio} style={{ display: 'flex', gap: 10, alignItems: 'flex-end', flexWrap: 'wrap', marginBottom: 14 }}>
              <div className="field" style={{ margin: 0, width: 90 }}>
                <label>Tooth</label>
                <input className="input mono" value={perioTooth} onChange={(e) => setPerioTooth(e.target.value)} />
              </div>
              <div className="field" style={{ margin: 0, width: 220 }}>
                <label>6-site PD (mm, comma-sep)</label>
                <input className="input mono" value={perioPD} onChange={(e) => setPerioPD(e.target.value)} />
              </div>
              <button type="submit" className="btn btn-primary"><Save size={14} /> Record 6-site entry</button>
              <button type="button" className="btn" onClick={() => window.print()}><Printer size={14} /> Print chart</button>
            </form>
          )}
          {perioCharts.map((pc) => (
            <div key={pc.id} className="table-wrap" style={{ marginBottom: 12 }}>
              <table className="cb-table">
                <thead>
                  <tr><th>Date: {formatDateIN(pc.chart_date)}</th><th>MB</th><th>B</th><th>DB</th><th>ML</th><th>L</th><th>DL</th><th>Mobility</th></tr>
                </thead>
                <tbody>
                  {pc.entries.map((en, i) => (
                    <tr key={i}>
                      <td className="mono" style={{ fontWeight: 600 }}>Tooth {en.tooth}</td>
                      {en.pd_mm.map((v, j) => <td key={j} className="tabular">{v === null ? '—' : `${v} mm`}</td>)}
                      <td className="tabular">Grade {en.mobility}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ))}
        </div>
      )}

      {/* 7. Orthodontic Tracking (Paid module) */}
      {tab === 'ortho' && (
        <div className="panel panel-body">
          {orthoCases.length === 0 ? (
            <div className="text-muted">No active orthodontic case for this patient. (Try Vikramaditya Rao on Ghodbunder branch to see the seeded Aligner case!)</div>
          ) : (
            orthoCases.map((oc) => (
              <div key={oc.id} style={{ marginBottom: 14 }}>
                <strong>{oc.appliance_type}</strong> · Stage {oc.current_stage} of {oc.total_stages} · <span className="badge badge-indigo">{oc.status}</span>
                <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginTop: 10 }}>
                  {oc.stages.map((s) => (
                    <div key={s.id} style={{ padding: '6px 10px', border: '1px solid var(--rule-strong)', borderRadius: 4, fontSize: 12 }}>
                      <strong>{s.stage_label}</strong> · {s.status}
                    </div>
                  ))}
                </div>
              </div>
            ))
          )}
        </div>
      )}

      {/* Create Plan Modal */}
      {planOpen && (
        <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Create treatment plan">
          <form className="cb-modal" onSubmit={createPlan}>
            <div className="cb-modal-header">
              <strong className="cb-icon-title"><ClipboardList size={15} /> Create two-stage plan (Tooth {selectedTooth})</strong>
              <button type="button" className="btn btn-sm" onClick={() => setPlanOpen(false)}><X size={14} /> Close</button>
            </div>
            <div className="cb-modal-body">
              <div className="field">
                <label>Plan title</label>
                <input className="input" value={planTitle} onChange={(e) => setPlanTitle(e.target.value)} required />
              </div>
              <div className="form-row">
                <div className="field">
                  <label>Stage 1 Fee (₹)</label>
                  <input className="input tabular" value={stage1Fee} onChange={(e) => setStage1Fee(e.target.value)} required />
                </div>
                <div className="field">
                  <label>Stage 2 Fee (₹)</label>
                  <input className="input tabular" value={stage2Fee} onChange={(e) => setStage2Fee(e.target.value)} required />
                </div>
              </div>
            </div>
            <div className="cb-modal-footer">
              <button type="button" className="btn" onClick={() => setPlanOpen(false)}>Cancel</button>
              <button type="submit" className="btn btn-primary">Save estimate</button>
            </div>
          </form>
        </div>
      )}

      {/* Consent Modal */}
      {consentPlan && (
        <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Capture informed consent">
          <form className="cb-modal" onSubmit={submitConsent}>
            <div className="cb-modal-header">
              <strong className="cb-icon-title"><ShieldCheck size={15} /> Informed Consent — {consentPlan.plan_number} v{consentPlan.plan_version}</strong>
              <button type="button" className="btn btn-sm" onClick={() => setConsentPlan(null)}><X size={14} /> Close</button>
            </div>
            <div className="cb-modal-body">
              <div className="field">
                <label>Signer name</label>
                <input className="input" value={signerName} onChange={(e) => setSignerName(e.target.value)} required />
              </div>
              <div className="field">
                <label>Signer authority</label>
                <select className="select" value={signerRel} onChange={(e) => setSignerRel(e.target.value)}>
                  <option value="self">Patient (Self)</option>
                  <option value="parent">Parent / Legal Guardian</option>
                  <option value="guardian">Authorized Guardian</option>
                </select>
              </div>
              {signerRel !== 'self' && (
                <label style={{ display: 'flex', gap: 8, alignItems: 'center', fontSize: 13 }}>
                  <input type="checkbox" checked={guardianChecked} onChange={(e) => setGuardianChecked(e.target.checked)} required />
                  Guardian authority verified for this minor/assisted patient.
                </label>
              )}
            </div>
            <div className="cb-modal-footer">
              <button type="button" className="btn" onClick={() => setConsentPlan(null)}>Cancel</button>
              <button type="submit" className="btn btn-primary">Record consent v{consentPlan.plan_version}</button>
            </div>
          </form>
        </div>
      )}

      {/* Addendum Modal */}
      {addendumFor && (
        <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Add signed addendum">
          <form className="cb-modal" onSubmit={submitAddendum}>
            <div className="cb-modal-header">
              <strong className="cb-icon-title"><FileSignature size={15} /> Linked Signed Addendum (Original Preserved)</strong>
              <button type="button" className="btn btn-sm" onClick={() => setAddendumFor(null)}><X size={14} /> Close</button>
            </div>
            <div className="cb-modal-body">
              <div className="field">
                <label>Reason for correction</label>
                <input className="input" value={addendumReason} onChange={(e) => setAddendumReason(e.target.value)} placeholder="e.g. Clarified working length measurement" required />
              </div>
              <div className="field">
                <label>Addendum text</label>
                <textarea className="textarea" value={addendumText} onChange={(e) => setAddendumText(e.target.value)} required />
              </div>
            </div>
            <div className="cb-modal-footer">
              <button type="button" className="btn" onClick={() => setAddendumFor(null)}>Cancel</button>
              <button type="submit" className="btn btn-primary">Sign addendum</button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
