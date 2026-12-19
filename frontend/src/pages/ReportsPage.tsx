import { useCallback, useEffect, useState } from 'react';
import { BarChart3, Building2, Download, GitBranch, Info, Printer } from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import type { MeResponse } from '../types';
import { formatDateIN, formatDateTimeIN, formatINR, formatRoleLabel } from '../utils/format';
import { useToast } from '../components/Toast';

const REPORTS = [
  { key: 'receivable_ageing', label: 'Receivable Ageing' },
  { key: 'collections', label: 'Collections & Deposits' },
  { key: 'unbilled_work', label: 'Unbilled Planned Work' },
  { key: 'daily_schedule', label: 'Daily Schedule' },
  { key: 'cancellations', label: 'Cancellations & No-shows' },
  { key: 'lab_pending', label: 'Lab History / Pending' },
];

const TOTAL_LABELS: Record<string, { label: string; kind: 'inr' | 'count' | 'mins' }> = {
  total_due_paise: { label: 'Total Balance Due', kind: 'inr' },
  gross_collected_paise: { label: 'Gross Collected', kind: 'inr' },
  refunded_paise: { label: 'Refunds', kind: 'inr' },
  net_collected_paise: { label: 'Net Collections', kind: 'inr' },
  unallocated_advance_paise: { label: 'Unallocated Advances', kind: 'inr' },
  unbilled_planned_paise: { label: 'Total Unbilled Planned', kind: 'inr' },
  lab_bill_total_paise: { label: 'Total Lab Bill', kind: 'inr' },
  patient_fee_total_paise: { label: 'Total Patient Fee', kind: 'inr' },
  accepted_plan_paise: { label: 'Accepted Plan Value', kind: 'inr' },
  presented_plan_paise: { label: 'Presented Plan Value', kind: 'inr' },
  count: { label: 'Total Records', kind: 'count' },
  appointments_count: { label: 'Total Appointments', kind: 'count' },
  cases_count: { label: 'Total Lab Cases', kind: 'count' },
  booked_minutes: { label: 'Booked Minutes', kind: 'mins' },
};

function isDateISO(v: string): boolean {
  return /^\d{4}-\d{2}-\d{2}$/.test(v);
}

export function ReportsPage({
  me,
  onTrace,
}: {
  me: MeResponse;
  onTrace: (type: string, id: string) => void;
}) {
  const { notify } = useToast();
  const [report, setReport] = useState('receivable_ageing');
  const [scope, setScope] = useState<'branch' | 'all'>('branch');
  const [data, setData] = useState<{
    report?: string;
    from?: string;
    to?: string;
    scope?: string;
    formula_note: string;
    columns: string[];
    rows: (string | number)[][];
    trace_links: { entity_type: string; entity_id: string }[];
    totals: Record<string, unknown>;
  } | null>(null);

  const load = useCallback(async () => {
    try {
      const res = await apiRequest<typeof data>(`/reports?report=${report}&scope=${scope}`);
      setData(res);
    } catch (e: unknown) {
      notify(e instanceof ApiClientError ? e.detail.message : 'Unable to load report', 'error');
    }
  }, [report, scope, notify]);

  useEffect(() => {
    load();
  }, [load]);

  const list = me.enabled_modules.includes('practice_analytics')
    ? [...REPORTS, { key: 'analytics_overview', label: 'Practice Analytics' }]
    : REPORTS;

  const activeReportLabel = list.find((r) => r.key === report)?.label ?? report;
  const activeBranch = me.branches.find((b) => b.id === me.user.active_branch_id) ?? me.branches[0];
  const scopeText = scope === 'all' ? 'Consolidated (All Branches)' : `${activeBranch?.name ?? 'Main Clinic'}${activeBranch?.code ? ` (${activeBranch.code})` : ''}`;

  const summaryItems = data
    ? Object.entries(data.totals)
        .filter(([k]) => k in TOTAL_LABELS)
        .map(([k, val]) => {
          const meta = TOTAL_LABELS[k];
          const num = typeof val === 'number' ? val : Number(val);
          const formatted =
            meta.kind === 'inr' ? formatINR(num) : meta.kind === 'mins' ? `${num} mins` : String(num);
          return { key: k, label: meta.label, value: formatted };
        })
    : [];

  return (
    <div>
      <div className="no-print" style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10, marginBottom: 12 }}>
        <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
          <span className="cb-meta-item" style={{ gap: 5 }}>
            <BarChart3 size={15} style={{ color: 'var(--accent-indigo)' }} />
            <select className="select" style={{ width: 'auto' }} value={report} onChange={(e) => setReport(e.target.value)} aria-label="Select report">
              {list.map((r) => <option key={r.key} value={r.key}>{r.label}</option>)}
            </select>
          </span>
          {me.enabled_modules.includes('multi_clinic') && me.user.all_branches_access && (
            <span className="cb-meta-item" style={{ gap: 5 }}>
              <Building2 size={14} style={{ color: 'var(--ink-muted)' }} />
              <select className="select" style={{ width: 'auto' }} value={scope} onChange={(e) => setScope(e.target.value as 'branch' | 'all')} aria-label="Branch scope">
                <option value="branch">Current branch</option>
                <option value="all">Consolidated (all branches)</option>
              </select>
            </span>
          )}
        </div>
        <div style={{ display: 'flex', gap: 8 }}>
          <a className="btn btn-sm" href={`/api/v1/reports?report=${report}&scope=${scope}&format=csv`}>
            <Download size={14} /> Export CSV
          </a>
          <button type="button" className="btn btn-sm btn-primary" onClick={() => window.print()}>
            <Printer size={14} /> Print report
          </button>
        </div>
      </div>

      {data && (
        <div>
          {/* Dedicated Print-Only Letterhead Header (appears cleanly at top of printed report!) */}
          <div className="print-only-flex print-letterhead">
            <div className="print-brand-row">
              <div className="print-brand-box">{me.clinic.logo_text || 'TS'}</div>
              <div>
                <h2 style={{ margin: 0, fontSize: 17, color: '#111' }}>{me.clinic.clinic_name}</h2>
                <div style={{ fontSize: 12, fontWeight: 600, color: '#333' }}>{scopeText}</div>
                <div style={{ fontSize: 11, color: '#555' }}>
                  Printed by: {me.user.full_name} ({formatRoleLabel(me.user.role)})
                </div>
              </div>
            </div>
            <div style={{ textAlign: 'right' }}>
              <div style={{ fontSize: 15, fontWeight: 700, color: '#2c3a61' }}>{activeReportLabel}</div>
              <div style={{ fontSize: 11, color: '#444', marginTop: 2 }}>
                Period: {data.from ? formatDateIN(data.from) : 'Start'} to {data.to ? formatDateIN(data.to) : 'Today'}
              </div>
              <div style={{ fontSize: 11, color: '#444' }}>
                Generated: <span className="tabular">{formatDateTimeIN()}</span>
              </div>
              <div style={{ fontSize: 11, color: '#444' }}>Rows: <strong className="tabular">{data.rows.length}</strong></div>
            </div>
          </div>

          <div className="callout callout-info cb-callout-row" style={{ fontSize: 12.5 }}>
            <Info size={14} />
            <span>{data.formula_note}</span>
          </div>

          <div className="table-wrap">
            <table className="cb-table">
              <thead>
                <tr>
                  <th style={{ width: 42, textAlign: 'center' }}>#</th>
                  {data.columns.map((c) => (
                    <th key={c} className={c.includes('(INR)') || c.includes('Bill') || c.includes('Fee') || c.includes('Duration') ? 'text-right' : ''}>
                      {c}
                    </th>
                  ))}
                  {data.trace_links.length > 0 && <th className="no-print">Trace</th>}
                </tr>
              </thead>
              <tbody>
                {data.rows.map((row, rIdx) => (
                  <tr key={rIdx}>
                    <td className="tabular" style={{ textAlign: 'center', color: 'var(--ink-muted)' }}>{rIdx + 1}</td>
                    {row.map((cell, cIdx) => {
                      const raw = String(cell);
                      const isMoney = raw.includes('₹');
                      const colName = data.columns[cIdx] || '';
                      const isNum = typeof cell === 'number' || colName.includes('Duration');
                      const display = isDateISO(raw) ? formatDateIN(raw) : raw;
                      return (
                        <td
                          key={cIdx}
                          className={isMoney || isNum ? 'text-right tabular' : isDateISO(raw) ? 'tabular' : ''}
                          style={isDateISO(raw) ? { whiteSpace: 'nowrap' } : undefined}
                        >
                          {display}
                        </td>
                      );
                    })}
                    {data.trace_links[rIdx] && (
                      <td className="no-print">
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={() => onTrace(data.trace_links[rIdx].entity_type, data.trace_links[rIdx].entity_id)}
                        >
                          <GitBranch size={12} /> Trace
                        </button>
                      </td>
                    )}
                  </tr>
                ))}
                {data.rows.length === 0 && (
                  <tr><td colSpan={data.columns.length + 2} className="text-muted">No rows match the selected filters.</td></tr>
                )}
              </tbody>
            </table>
          </div>

          {summaryItems.length > 0 && (
            <div className="print-report-totals print-keep-together" aria-label="Report totals">
              {summaryItems.map((it) => (
                <div key={it.key}>
                  <span style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: '0.04em', marginRight: 6 }}>
                    {it.label}:
                  </span>
                  <strong className="tabular">{it.value}</strong>
                </div>
              ))}
            </div>
          )}

          <div className="print-only-flex print-sign-row print-keep-together">
            <div>
              <div style={{ fontWeight: 600, color: '#222' }}>{me.clinic.clinic_name} — {activeReportLabel}</div>
              <div>Generated from live local ledger. Sensitive clinical notes are excluded from operational reports.</div>
            </div>
            <div className="print-sign-box">
              <div className="print-sign-line">Verified By</div>
              <div style={{ fontSize: 10.5, color: '#666' }}>{me.user.full_name}</div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
