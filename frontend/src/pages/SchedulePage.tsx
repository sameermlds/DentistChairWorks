import { useCallback, useEffect, useState } from 'react';
import {
  CalendarPlus,
  CalendarCheck,
  ArrowRightLeft,
  AlertTriangle,
  Clock,
  Tv,
  UserCheck,
  CheckCircle2,
  Stethoscope,
  Ticket,
  UserPlus,
  Plus,
  X,
  UserRound,
} from 'lucide-react';
import { apiRequest, ApiClientError, makeIdempotencyKey } from '../api/client';
import type { AppointmentItem, MeResponse, PatientSummary } from '../types';
import { formatDateIN, todayISO } from '../utils/format';
import { DentalChairDiagram, DentalChairMiniIcon, getChairAccent } from '../components/DentalChairIcon';
import { StatusBadge } from '../components/StatusBadge';
import { useToast } from '../components/Toast';

interface ScheduleResponse {
  date: string;
  chairs: { id: string; code: string; name: string; description: string }[];
  dentists: { id: string; full_name: string; speciality: string }[];
  appointments: AppointmentItem[];
  waitlist: {
    id: string;
    patient_id: string;
    patient_number: string;
    patient_name: string;
    preferred_time_window: string;
    duration_minutes: number;
    reason: string;
    priority: string;
  }[];
}

const SLOTS = [
  '09:00', '09:30', '10:00', '10:30', '11:00', '11:30',
  '12:00', '12:30', '13:00', '14:30', '15:00', '15:30',
  '16:00', '16:30', '17:00', '17:30', '18:00', '18:30', '19:00',
];

export function SchedulePage({
  me,
  onOpenChairside,
  onOpenWaitingDisplay,
}: {
  me: MeResponse;
  onOpenChairside: (patientId: string, appointmentId?: string) => void;
  onOpenWaitingDisplay: () => void;
}) {
  const { notify } = useToast();
  const [date, setDate] = useState(todayISO());
  const [data, setData] = useState<ScheduleResponse | null>(null);
  const [patients, setPatients] = useState<PatientSummary[]>([]);
  const [loading, setLoading] = useState(true);

  // Booking modal state (draft preserved on conflict!)
  const [bookOpen, setBookOpen] = useState(false);
  const [patientId, setPatientId] = useState('');
  const [dentistId, setDentistId] = useState('');
  const [chairId, setChairId] = useState('');
  const [startTime, setStartTime] = useState('10:00');
  const [duration, setDuration] = useState(30);
  const [reason, setReason] = useState('');
  const [repeatWeeks, setRepeatWeeks] = useState(0);
  const [waitlistId, setWaitlistId] = useState<string | undefined>();
  const [bookError, setBookError] = useState<{
    message: string;
    code: string;
    alternatives: { label: string; chair_id: string; start_time: string }[];
  } | null>(null);

  // Keyboard-accessible Move modal state
  const [moveAppt, setMoveAppt] = useState<AppointmentItem | null>(null);
  const [moveChair, setMoveChair] = useState('');
  const [moveTime, setMoveTime] = useState('10:30');
  const [moveError, setMoveError] = useState<string | null>(null);

  // Waitlist add
  const [wlOpen, setWlOpen] = useState(false);
  const [wlPatientId, setWlPatientId] = useState('');
  const [wlReason, setWlReason] = useState('');

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [sched, pats] = await Promise.all([
        apiRequest<ScheduleResponse>(`/appointments/schedule?date=${date}`),
        apiRequest<{ patients: PatientSummary[] }>('/patients?limit=200'),
      ]);
      setData(sched);
      setPatients(pats.patients);
      if (!dentistId && sched.dentists.length > 0) setDentistId(sched.dentists[0].id);
      if (!chairId && sched.chairs.length > 0) {
        const c2 = sched.chairs.find((c) => c.name.includes('2')) || sched.chairs[0];
        setChairId(c2.id);
      }
      if (!patientId && pats.patients.length > 0) setPatientId(pats.patients[0].id);
    } catch (e: unknown) {
      notify(e instanceof ApiClientError ? e.detail.message : 'Failed to load schedule', 'error');
    } finally {
      setLoading(false);
    }
  }, [date, dentistId, chairId, patientId, notify]);

  useEffect(() => {
    load();
  }, [load]);

  // Keyboard shortcut: press 'n' outside inputs to open Book visit
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
      if (e.key === 'n' && !e.metaKey && !e.ctrlKey && !bookOpen) {
        e.preventDefault();
        setBookError(null);
        setBookOpen(true);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [bookOpen]);

  function openBookingAt(cId: string, time: string) {
    setChairId(cId);
    setStartTime(time);
    setWaitlistId(undefined);
    setBookError(null);
    setBookOpen(true);
  }

  async function submitBooking(e: React.FormEvent) {
    e.preventDefault();
    setBookError(null);
    try {
      const res = await apiRequest<{ id: string; token_number: string; created_count: number }>(
        '/appointments',
        {
          method: 'POST',
          idempotencyKey: makeIdempotencyKey('book'),
          body: JSON.stringify({
            patient_id: patientId,
            dentist_id: dentistId,
            chair_id: chairId,
            appt_date: date,
            start_time: startTime,
            duration_minutes: Number(duration),
            reason,
            repeat_weeks: Number(repeatWeeks),
            waitlist_entry_id: waitlistId,
          }),
        },
      );
      notify(`Booked token ${res.token_number} (${res.created_count} visit${res.created_count > 1 ? 's' : ''}).`);
      setBookOpen(false);
      setReason('');
      setRepeatWeeks(0);
      load();
    } catch (err: unknown) {
      if (err instanceof ApiClientError) {
        const alts = Array.isArray(err.detail.context?.alternatives)
          ? (err.detail.context.alternatives as { label: string; chair_id: string; start_time: string }[])
          : [];
        setBookError({ message: err.detail.message, code: err.detail.code, alternatives: alts });
      } else {
        setBookError({ message: 'Unable to save booking.', code: 'INTERNAL_ERROR', alternatives: [] });
      }
    }
  }

  async function changeStatus(appt: AppointmentItem, status: string) {
    try {
      await apiRequest(`/appointments/${appt.id}/status`, {
        method: 'PATCH',
        body: JSON.stringify({ status, version: appt.version }),
      });
      notify(`${appt.patient_name} marked ${status.replace('_', ' ')}.`);
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Status update failed', 'error');
    }
  }

  async function submitMove(e: React.FormEvent) {
    e.preventDefault();
    if (!moveAppt) return;
    setMoveError(null);
    try {
      await apiRequest(`/appointments/${moveAppt.id}/move`, {
        method: 'PATCH',
        body: JSON.stringify({
          chair_id: moveChair,
          start_time: moveTime,
          version: moveAppt.version,
        }),
      });
      notify(`Moved ${moveAppt.patient_name} to ${moveTime}.`);
      setMoveAppt(null);
      load();
    } catch (err: unknown) {
      setMoveError(err instanceof ApiClientError ? err.detail.message : 'Could not move visit.');
    }
  }

  async function handleDrop(chairIdTarget: string, timeTarget: string, e: React.DragEvent) {
    e.preventDefault();
    const apptId = e.dataTransfer.getData('text/plain');
    const appt = data?.appointments.find((a) => a.id === apptId);
    if (!appt) return;
    try {
      await apiRequest(`/appointments/${appt.id}/move`, {
        method: 'PATCH',
        body: JSON.stringify({ chair_id: chairIdTarget, start_time: timeTarget, version: appt.version }),
      });
      notify(`Moved ${appt.patient_name} to ${timeTarget}.`);
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Conflict moving visit', 'error');
    }
  }

  async function submitWaitlist(e: React.FormEvent) {
    e.preventDefault();
    try {
      await apiRequest('/waitlist', {
        method: 'POST',
        body: JSON.stringify({ patient_id: wlPatientId || patientId, reason: wlReason }),
      });
      notify('Added patient to waiting list.');
      setWlOpen(false);
      setWlReason('');
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Failed to add waitlist entry', 'error');
    }
  }

  return (
    <div>
      {/* Clean Reception Toolbar — single prominent primary CTA */}
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', flexWrap: 'wrap', gap: 10, marginBottom: 14 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <input
            type="date"
            className="input"
            style={{ width: 'auto' }}
            value={date}
            onChange={(e) => setDate(e.target.value)}
            aria-label="Schedule date"
          />
          <button type="button" className="btn btn-sm" onClick={() => setDate(todayISO())}>
            <CalendarCheck size={14} /> Today ({formatDateIN(todayISO())})
          </button>
          <button type="button" className="btn btn-sm" onClick={onOpenWaitingDisplay}>
            <Tv size={14} /> Waiting display
          </button>
        </div>

        <button
          type="button"
          className="btn btn-primary btn-touch"
          onClick={() => {
            setBookError(null);
            setWaitlistId(undefined);
            setBookOpen(true);
          }}
        >
          <CalendarPlus size={16} /> Book visit <span style={{ opacity: 0.75, fontSize: 11 }}>(N)</span>
        </button>
      </div>

      {loading && !data && <div className="panel panel-body text-muted">Loading chair schedule…</div>}

      {data && (
        <div className="schedule-layout">
          {/* Chair Time Grid */}
          <div className="table-wrap">
            <table className="time-grid">
              <thead>
                <tr>
                  <th style={{ width: 68 }}>
                    <span className="cb-th-inner"><Clock size={13} /> Time</span>
                  </th>
                  {data.chairs.map((ch) => {
                    const accent = getChairAccent(ch.name, ch.description, ch.code);
                    const chairAppts = data.appointments.filter((a) => a.chair_id === ch.id);
                    const isOccupied = chairAppts.some((a) => a.status === 'in_chair');
                    const activeCount = chairAppts.filter((a) => !['cancelled', 'no_show'].includes(a.status)).length;
                    return (
                      <th key={ch.id} className="cb-chair-th">
                        <div className="cb-chair-head">
                          <div
                            className="cb-chair-tile"
                            style={{ background: accent.bg, borderColor: accent.border }}
                            title={`${ch.name} (${ch.code}) — ${ch.description}`}
                          >
                            <DentalChairDiagram accent={accent} size={56} occupied={isOccupied} />
                          </div>
                          <div className="cb-chair-info">
                            <div className="cb-chair-title-row">
                              <span className="cb-chair-name">{ch.name}</span>
                              <span
                                className="cb-chair-code"
                                style={{
                                  background: accent.pillBg,
                                  color: accent.pillColor,
                                  borderColor: accent.pillBorder,
                                }}
                              >
                                {ch.code}
                              </span>
                              {accent.tag && (
                                <span className="badge badge-neutral" style={{ padding: '1px 6px', fontSize: 10 }}>
                                  {accent.tag}
                                </span>
                              )}
                            </div>
                            <div className="cb-chair-desc">{ch.description}</div>
                            <div className="cb-chair-meta-row">
                              <span className="cb-meta-item" style={{ color: isOccupied ? 'var(--accent-indigo)' : 'var(--status-ok)' }}>
                                <DentalChairMiniIcon size={11} />
                                {isOccupied ? 'Patient in chair' : 'Available'}
                              </span>
                              <span>·</span>
                              <span className="tabular">{activeCount} visit{activeCount === 1 ? '' : 's'}</span>
                            </div>
                          </div>
                        </div>
                      </th>
                    );
                  })}
                </tr>
              </thead>
              <tbody>
                {SLOTS.map((slot) => (
                  <tr key={slot}>
                    <td className="time-label">{slot}</td>
                    {data.chairs.map((ch) => {
                      const matches = data.appointments.filter(
                        (a) => a.chair_id === ch.id && a.start_time === slot,
                      );
                      return (
                        <td
                          key={ch.id}
                          className="slot-cell"
                          onDragOver={(e) => e.preventDefault()}
                          onDrop={(e) => handleDrop(ch.id, slot, e)}
                          onClick={() => {
                            if (matches.length === 0) openBookingAt(ch.id, slot);
                          }}
                          title={matches.length === 0 ? `Click to book ${ch.name} at ${slot}` : undefined}
                        >
                          {matches.map((a) => {
                            return (
                              <div
                                key={a.id}
                                className={`appt-block status-${a.status}`}
                                draggable
                                onDragStart={(e) => e.dataTransfer.setData('text/plain', a.id)}
                              >
                                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                                  <strong className="cb-meta-item" style={{ fontSize: 12.5, gap: 4 }}>
                                    <UserRound size={12} style={{ opacity: 0.7 }} />
                                    {a.patient_name}
                                  </strong>
                                  <StatusBadge status={a.status} style={{ padding: '1px 6px', fontSize: 10.5 }} />
                                </div>
                                <div className="cb-appt-meta tabular">
                                  <span className="cb-meta-item">
                                    <Clock size={11} />
                                    {a.start_time}–{a.end_time}
                                  </span>
                                  <span className="cb-meta-item">
                                    <Stethoscope size={11} />
                                    {a.dentist_name}
                                  </span>
                                  <span className="cb-meta-item">
                                    <Ticket size={11} />
                                    {a.token_number}
                                  </span>
                                </div>
                                {a.overdue_lab_case && (
                                  <div className="cb-meta-item" style={{ fontSize: 11, color: 'var(--status-danger)', fontWeight: 600 }}>
                                    <AlertTriangle size={11} />
                                    Lab overdue: {a.overdue_lab_case.case_number}
                                  </div>
                                )}
                                <div style={{ display: 'flex', gap: 4, flexWrap: 'wrap', marginTop: 4 }}>
                                  {a.status === 'scheduled' || a.status === 'confirmed' ? (
                                    <button type="button" className="btn btn-sm" onClick={(e) => { e.stopPropagation(); changeStatus(a, 'arrived'); }}>
                                      <UserCheck size={12} /> Arrived
                                    </button>
                                  ) : null}
                                  {a.status === 'arrived' ? (
                                    <button type="button" className="btn btn-sm btn-primary" onClick={(e) => { e.stopPropagation(); changeStatus(a, 'in_chair'); }}>
                                      <DentalChairMiniIcon size={13} /> Seat patient
                                    </button>
                                  ) : null}
                                  {a.status === 'in_chair' ? (
                                    <button type="button" className="btn btn-sm" onClick={(e) => { e.stopPropagation(); changeStatus(a, 'checked_out'); }}>
                                      <CheckCircle2 size={12} /> Check out
                                    </button>
                                  ) : null}
                                  {!['checked_out', 'cancelled', 'no_show'].includes(a.status) && (
                                    <button
                                      type="button"
                                      className="btn btn-sm"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setMoveAppt(a);
                                        setMoveChair(a.chair_id);
                                        setMoveTime(a.start_time);
                                        setMoveError(null);
                                      }}
                                      title="Keyboard alternative to drag-and-drop"
                                    >
                                      <ArrowRightLeft size={11} /> Move
                                    </button>
                                  )}
                                  {me.user.has_clinical_read && (
                                    <button
                                      type="button"
                                      className="btn btn-sm"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        onOpenChairside(a.patient_id, a.id);
                                      }}
                                    >
                                      <Stethoscope size={12} /> Chart
                                    </button>
                                  )}
                                </div>
                              </div>
                            );
                          })}
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {/* Narrow Waiting List Column */}
          <aside className="panel" aria-label="Waiting list">
            <div className="panel-header">
              <h2 className="panel-title">
                <Clock size={14} />
                Waiting list ({data.waitlist.length})
              </h2>
              <button type="button" className="btn btn-sm" onClick={() => setWlOpen(true)}>
                <Plus size={12} /> Add
              </button>
            </div>
            <div className="panel-body" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              {data.waitlist.length === 0 && (
                <div className="text-muted" style={{ fontSize: 12.5 }}>No patients waiting for a slot.</div>
              )}
              {data.waitlist.map((w) => (
                <div
                  key={w.id}
                  style={{
                    borderBottom: '1px solid var(--rule-hairline)',
                    paddingBottom: 10,
                  }}
                >
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                    <strong className="cb-meta-item" style={{ fontSize: 13, gap: 4 }}>
                      <UserRound size={12} style={{ opacity: 0.65 }} />
                      {w.patient_name}
                    </strong>
                    {w.priority === 'urgent' && (
                      <span className="badge badge-danger">
                        <AlertTriangle size={11} /> Urgent
                      </span>
                    )}
                  </div>
                  <div className="text-muted" style={{ fontSize: 12 }}>
                    {w.reason || 'Flexible visit'} · {w.duration_minutes}m · {w.preferred_time_window}
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    style={{ marginTop: 6 }}
                    onClick={() => {
                      setPatientId(w.patient_id);
                      setDuration(w.duration_minutes);
                      setReason(w.reason);
                      setWaitlistId(w.id);
                      setBookError(null);
                      setBookOpen(true);
                    }}
                  >
                    <CalendarPlus size={12} /> Assign slot
                  </button>
                </div>
              ))}
              <div className="text-muted" style={{ fontSize: 11.5 }}>
                Front-desk view excludes clinical notes and diagnoses. Drag blocks or use <strong>Move</strong> for keyboard rescheduling.
              </div>
            </div>
          </aside>
        </div>
      )}

      {/* Book Visit Modal */}
      {bookOpen && data && (
        <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Book visit">
          <form className="cb-modal" onSubmit={submitBooking}>
            <div className="cb-modal-header">
              <strong className="cb-icon-title"><CalendarPlus size={15} /> Book visit</strong>
              <button type="button" className="btn btn-sm" onClick={() => setBookOpen(false)}><X size={14} /> Close</button>
            </div>
            <div className="cb-modal-body">
              {bookError && (
                <div className="callout callout-danger" role="alert">
                  <div style={{ fontWeight: 600 }}>{bookError.message}</div>
                  <div className="mono" style={{ fontSize: 11, marginTop: 2 }}>Code: {bookError.code}</div>
                  {bookError.alternatives.length > 0 && (
                    <div style={{ marginTop: 8 }}>
                      <div style={{ fontSize: 12, fontWeight: 600, marginBottom: 4 }}>Genuinely free alternatives:</div>
                      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
                        {bookError.alternatives.map((alt, i) => (
                          <button
                            key={i}
                            type="button"
                            className="btn btn-sm"
                            onClick={() => {
                              setChairId(alt.chair_id);
                              setStartTime(alt.start_time);
                              setBookError(null);
                            }}
                          >
                            {alt.label}
                          </button>
                        ))}
                      </div>
                    </div>
                  )}
                </div>
              )}

              <div className="field">
                <label htmlFor="bk-patient">Patient</label>
                <select id="bk-patient" className="select" value={patientId} onChange={(e) => setPatientId(e.target.value)} required>
                  {patients.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.full_name} ({p.patient_number}) · {p.phone}
                    </option>
                  ))}
                </select>
              </div>
              <div className="cb-chair-selector-cards" role="group" aria-label="Choose dental chair">
                {data.chairs.map((c) => {
                  const accent = getChairAccent(c.name, c.description, c.code);
                  const active = chairId === c.id;
                  return (
                    <button
                      key={c.id}
                      type="button"
                      className={`cb-chair-option ${active ? 'selected' : ''}`}
                      aria-pressed={active}
                      onClick={() => setChairId(c.id)}
                    >
                      <div
                        className="cb-chair-tile"
                        style={{ width: 48, height: 38, background: accent.bg, borderColor: accent.border }}
                      >
                        <DentalChairDiagram accent={accent} size={42} />
                      </div>
                      <div style={{ minWidth: 0 }}>
                        <div style={{ fontWeight: 600, fontSize: 12.5 }}>{c.name}</div>
                        <div className="text-muted mono" style={{ fontSize: 10.5 }}>{c.code}{accent.tag ? ` · ${accent.tag}` : ''}</div>
                      </div>
                    </button>
                  );
                })}
              </div>
              <div className="form-row">
                <div className="field">
                  <label htmlFor="bk-chair" className="cb-meta-item" style={{ gap: 4 }}>
                    <DentalChairMiniIcon size={12} /> Chair
                  </label>
                  <select id="bk-chair" className="select" value={chairId} onChange={(e) => setChairId(e.target.value)} required>
                    {data.chairs.map((c) => (
                      <option key={c.id} value={c.id}>{c.name}</option>
                    ))}
                  </select>
                </div>
                <div className="field">
                  <label htmlFor="bk-dentist">Dentist</label>
                  <select id="bk-dentist" className="select" value={dentistId} onChange={(e) => setDentistId(e.target.value)} required>
                    {data.dentists.map((d) => (
                      <option key={d.id} value={d.id}>{d.full_name}</option>
                    ))}
                  </select>
                </div>
              </div>
              <div className="form-row-3">
                <div className="field">
                  <label htmlFor="bk-time">Start time</label>
                  <select id="bk-time" className="select" value={startTime} onChange={(e) => setStartTime(e.target.value)}>
                    {SLOTS.map((s) => <option key={s} value={s}>{s}</option>)}
                  </select>
                </div>
                <div className="field">
                  <label htmlFor="bk-dur">Duration (min)</label>
                  <select id="bk-dur" className="select" value={duration} onChange={(e) => setDuration(Number(e.target.value))}>
                    {[15, 20, 30, 45, 60, 90].map((m) => <option key={m} value={m}>{m} mins</option>)}
                  </select>
                </div>
                <div className="field">
                  <label htmlFor="bk-rep">Repeat weekly</label>
                  <select id="bk-rep" className="select" value={repeatWeeks} onChange={(e) => setRepeatWeeks(Number(e.target.value))}>
                    <option value={0}>Once</option>
                    <option value={1}>+1 week</option>
                    <option value={2}>+2 weeks</option>
                    <option value={4}>+4 weeks</option>
                  </select>
                </div>
              </div>
              <div className="field">
                <label htmlFor="bk-reason">Visit reason (non-clinical operational label)</label>
                <input id="bk-reason" className="input" value={reason} onChange={(e) => setReason(e.target.value)} placeholder="e.g. Consultation, follow-up" />
              </div>
            </div>
            <div className="cb-modal-footer">
              <button type="button" className="btn" onClick={() => setBookOpen(false)}>Cancel</button>
              <button type="submit" className="btn btn-primary">Confirm booking</button>
            </div>
          </form>
        </div>
      )}

      {/* Keyboard Move Modal */}
      {moveAppt && data && (
        <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Move appointment">
          <form className="cb-modal" onSubmit={submitMove}>
            <div className="cb-modal-header">
              <strong className="cb-icon-title"><ArrowRightLeft size={15} /> Move visit — {moveAppt.patient_name}</strong>
              <button type="button" className="btn btn-sm" onClick={() => setMoveAppt(null)}><X size={14} /> Close</button>
            </div>
            <div className="cb-modal-body">
              {moveError && <div className="callout callout-danger">{moveError}</div>}
              <div className="cb-chair-selector-cards" role="group" aria-label="Choose destination chair">
                {data.chairs.map((c) => {
                  const accent = getChairAccent(c.name, c.description, c.code);
                  const active = moveChair === c.id;
                  return (
                    <button
                      key={c.id}
                      type="button"
                      className={`cb-chair-option ${active ? 'selected' : ''}`}
                      aria-pressed={active}
                      onClick={() => setMoveChair(c.id)}
                    >
                      <div
                        className="cb-chair-tile"
                        style={{ width: 48, height: 38, background: accent.bg, borderColor: accent.border }}
                      >
                        <DentalChairDiagram accent={accent} size={42} />
                      </div>
                      <div style={{ minWidth: 0 }}>
                        <div style={{ fontWeight: 600, fontSize: 12.5 }}>{c.name}</div>
                        <div className="text-muted mono" style={{ fontSize: 10.5 }}>{c.code}{accent.tag ? ` · ${accent.tag}` : ''}</div>
                      </div>
                    </button>
                  );
                })}
              </div>
              <div className="form-row">
                <div className="field">
                  <label htmlFor="mv-chair" className="cb-meta-item" style={{ gap: 4 }}>
                    <DentalChairMiniIcon size={12} /> New chair
                  </label>
                  <select id="mv-chair" className="select" value={moveChair} onChange={(e) => setMoveChair(e.target.value)}>
                    {data.chairs.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
                  </select>
                </div>
                <div className="field">
                  <label htmlFor="mv-time">New time</label>
                  <select id="mv-time" className="select" value={moveTime} onChange={(e) => setMoveTime(e.target.value)}>
                    {SLOTS.map((s) => <option key={s} value={s}>{s}</option>)}
                  </select>
                </div>
              </div>
            </div>
            <div className="cb-modal-footer">
              <button type="button" className="btn" onClick={() => setMoveAppt(null)}>Cancel</button>
              <button type="submit" className="btn btn-primary">Move slot</button>
            </div>
          </form>
        </div>
      )}

      {/* Add to Waitlist Modal */}
      {wlOpen && (
        <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Add to waiting list">
          <form className="cb-modal" onSubmit={submitWaitlist}>
            <div className="cb-modal-header">
              <strong className="cb-icon-title"><UserPlus size={15} /> Add to waiting list</strong>
              <button type="button" className="btn btn-sm" onClick={() => setWlOpen(false)}><X size={14} /> Close</button>
            </div>
            <div className="cb-modal-body">
              <div className="field">
                <label htmlFor="wl-pat">Patient</label>
                <select id="wl-pat" className="select" value={wlPatientId || patientId} onChange={(e) => setWlPatientId(e.target.value)}>
                  {patients.map((p) => <option key={p.id} value={p.id}>{p.full_name} ({p.patient_number})</option>)}
                </select>
              </div>
              <div className="field">
                <label htmlFor="wl-reason">Reason</label>
                <input id="wl-reason" className="input" value={wlReason} onChange={(e) => setWlReason(e.target.value)} placeholder="e.g. Wants earlier slot" />
              </div>
            </div>
            <div className="cb-modal-footer">
              <button type="button" className="btn" onClick={() => setWlOpen(false)}>Cancel</button>
              <button type="submit" className="btn btn-primary">Add to list</button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
