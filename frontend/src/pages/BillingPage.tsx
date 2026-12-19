import { useCallback, useEffect, useState } from 'react';
import {
  AlertCircle,
  ArrowDownToLine,
  ArrowLeft,
  CalendarCheck,
  Clock,
  FileText,
  GitBranch,
  IndianRupee,
  Plus,
  Printer,
  Receipt,
  ReceiptIndianRupee,
  Wallet,
  X,
} from 'lucide-react';
import { apiRequest, ApiClientError, makeIdempotencyKey } from '../api/client';
import type { MeResponse, PatientSummary } from '../types';
import { amountInWordsINR, formatDateIN, formatDateTimeIN, formatINR, parseINRToPaise } from '../utils/format';
import { StatusBadge } from '../components/StatusBadge';
import { useToast } from '../components/Toast';

interface BillingData {
  today: string;
  summary: {
    invoiced_total_paise: number;
    receipts_net_total_paise: number;
    outstanding_balance_paise: number;
    unallocated_advance_paise: number;
  };
  invoices: {
    id: string;
    invoice_number: string;
    patient_id: string;
    patient_name: string;
    doc_type: string;
    invoice_date: string;
    total_paise: number;
    allocated_advance_paise: number;
    paid_paise: number;
    balance_paise: number;
    status: string;
  }[];
  receipts: {
    id: string;
    receipt_number: string;
    patient_id: string;
    patient_name: string;
    receipt_date: string;
    receipt_type: string;
    payment_mode: string;
    reference_no: string;
    amount_paise: number;
    unallocated_paise: number;
  }[];
  unbilled_stages: {
    plan_item_id: string;
    plan_number: string;
    patient_id: string;
    patient_name: string;
    stage_label: string;
    procedure_name: string;
    tooth_fdi: string;
    amount_paise: number;
    tax_profile_id?: string | null;
    work_status: string;
  }[];
}

export function BillingPage({
  me,
  onTrace,
}: {
  me: MeResponse;
  onTrace: (type: string, id: string) => void;
}) {
  const { notify } = useToast();
  const [data, setData] = useState<BillingData | null>(null);
  const [patients, setPatients] = useState<PatientSummary[]>([]);
  const [tab, setTab] = useState<'invoices' | 'receipts' | 'unbilled'>('invoices');

  const [advOpen, setAdvOpen] = useState(false);
  const [rcpPatient, setRcpPatient] = useState('');
  const [rcpType, setRcpType] = useState<'advance' | 'invoice_payment'>('advance');
  const [rcpInvoiceId, setRcpInvoiceId] = useState('');
  const [rcpMode, setRcpMode] = useState('UPI');
  const [rcpAmt, setRcpAmt] = useState('1000');
  const [rcpRef, setRcpRef] = useState('');

  const [printInv, setPrintInv] = useState<{
    invoice: {
      invoice_number: string;
      financial_year?: string;
      doc_type: string;
      invoice_date: string;
      due_date?: string | null;
      place_of_supply_state?: string;
      place_of_supply_code?: string;
      seller: { clinic_name?: string; branch?: string; gstin?: string; address?: string; state?: string; state_code?: string };
      buyer: { name?: string; phone?: string };
      subtotal_paise: number;
      discount_paise: number;
      taxable_paise?: number;
      exempt_paise?: number;
      cgst_paise: number;
      sgst_paise: number;
      igst_paise?: number;
      round_off_paise?: number;
      total_paise: number;
      allocated_advance_paise: number;
      paid_paise: number;
      credited_paise?: number;
      balance_paise: number;
      status?: string;
      notes?: string;
      created_by_name?: string;
    };
    branch?: {
      code?: string;
      name?: string;
      address_line1?: string;
      address_line2?: string;
      city?: string;
      state?: string;
      state_code?: string;
      pin_code?: string;
      phone?: string;
      email?: string;
      gstin?: string;
    };
    patient?: {
      patient_number?: string;
      full_name?: string;
      phone?: string;
      email?: string;
      address_line1?: string;
      city?: string;
      state?: string;
      pin_code?: string;
      guardian_name?: string;
      guardian_relation?: string;
    };
    items: {
      id: string;
      description: string;
      tooth_label?: string;
      hsn_sac: string;
      tax_treatment?: string;
      quantity_milli?: number;
      unit_rate_paise?: number;
      discount_paise?: number;
      taxable_paise?: number;
      exempt_paise?: number;
      cgst_bps?: number;
      sgst_bps?: number;
      igst_bps?: number;
      cgst_paise?: number;
      sgst_paise?: number;
      igst_paise?: number;
      line_total_paise: number;
      provider_name?: string;
    }[];
    payments?: {
      receipt_number: string;
      date: string;
      kind: 'advance_applied' | 'invoice_payment';
      payment_mode: string;
      reference_no: string;
      amount_paise: number;
    }[];
    credit_notes?: {
      credit_note_number: string;
      note_date: string;
      reason: string;
      amount_paise: number;
    }[];
  } | null>(null);

  const load = useCallback(async () => {
    const [b, p] = await Promise.all([
      apiRequest<BillingData>('/billing/overview'),
      apiRequest<{ patients: PatientSummary[] }>('/patients?limit=200'),
    ]);
    setData(b);
    setPatients(p.patients);
    if (!rcpPatient && p.patients.length > 0) setRcpPatient(p.patients[0].id);
  }, [rcpPatient]);

  useEffect(() => {
    load().catch(() => {});
  }, [load]);

  async function billStage(stage: BillingData['unbilled_stages'][number]) {
    try {
      const res = await apiRequest<{ invoice_number: string }>('/billing/invoices', {
        method: 'POST',
        idempotencyKey: makeIdempotencyKey('inv'),
        body: JSON.stringify({
          patient_id: stage.patient_id,
          lines: [{
            plan_item_id: stage.plan_item_id,
            description: `${stage.stage_label} — ${stage.procedure_name}`,
            tooth_label: stage.tooth_fdi,
            unit_rate_paise: stage.amount_paise,
            tax_profile_id: stage.tax_profile_id || undefined,
          }],
        }),
      });
      notify(`Issued ${res.invoice_number}.`);
      load();
      setTab('invoices');
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Billing failed', 'error');
    }
  }

  async function submitReceipt(e: React.FormEvent) {
    e.preventDefault();
    const paise = parseINRToPaise(rcpAmt);
    if (!paise) {
      notify('Enter a valid INR amount.', 'error');
      return;
    }
    try {
      const res = await apiRequest<{ receipt_number: string }>('/billing/receipts', {
        method: 'POST',
        idempotencyKey: makeIdempotencyKey('rcp'),
        body: JSON.stringify({
          patient_id: rcpPatient,
          receipt_type: rcpType,
          invoice_id: rcpType === 'invoice_payment' ? rcpInvoiceId : undefined,
          payment_mode: rcpMode,
          reference_no: rcpRef,
          amount_paise: paise,
        }),
      });
      notify(`Receipt ${res.receipt_number} posted.`);
      setAdvOpen(false);
      setRcpRef('');
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Payment failed', 'error');
    }
  }

  async function allocateFirstAdvance(inv: BillingData['invoices'][number]) {
    const adv = data?.receipts.find((r) => r.patient_id === inv.patient_id && r.receipt_type === 'advance' && r.unallocated_paise > 0);
    if (!adv) {
      notify('No unallocated advance found for this patient.', 'error');
      return;
    }
    const amt = Math.min(adv.unallocated_paise, inv.balance_paise);
    try {
      await apiRequest('/billing/advances/allocate', {
        method: 'POST',
        body: JSON.stringify({ receipt_id: adv.id, invoice_id: inv.id, amount_paise: amt }),
      });
      notify(`Allocated ${formatINR(amt)} from ${adv.receipt_number} (no duplicate collection).`);
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Allocation failed', 'error');
    }
  }

  async function openPrint(invId: string) {
    const detail = await apiRequest<typeof printInv>(`/billing/invoices/${invId}`);
    setPrintInv(detail);
  }

  async function closeDay() {
    try {
      const res = await apiRequest<{ net_paise: number; closing_date: string }>('/billing/daily-closing', {
        method: 'POST',
        body: JSON.stringify({}),
      });
      notify(`Daily closing saved for ${formatDateIN(res.closing_date)}: net ${formatINR(res.net_paise)}.`);
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Closing failed', 'error');
    }
  }

  if (printInv) {
    const inv = printInv.invoice;
    const br = printInv.branch;
    const pt = printInv.patient;
    const statusKey = inv.status || (inv.balance_paise === 0 ? 'paid' : inv.paid_paise + inv.allocated_advance_paise > 0 ? 'part_paid' : 'issued');
    const statusLabel = statusKey === 'paid' ? 'PAID IN FULL' : statusKey === 'part_paid' ? 'PART PAID' : statusKey === 'credited' ? 'CREDITED' : 'PAYMENT DUE';
    const docHeading = inv.doc_type === 'tax_invoice' ? 'TAX INVOICE' : 'BILL OF SUPPLY';
    const branchAddress = [br?.address_line1 || inv.seller.address, br?.address_line2, br?.city, br?.state, br?.pin_code]
      .filter((s): s is string => Boolean(s))
      .filter((seg, i, arr) => i === 0 || !arr.slice(0, i).some((prev) => prev.toLowerCase().includes(seg.toLowerCase())))
      .join(', ');
    const patientAddress = [pt?.address_line1, pt?.city, pt?.state, pt?.pin_code]
      .filter((s): s is string => Boolean(s))
      .filter((seg, i, arr) => i === 0 || !arr.slice(0, i).some((prev) => prev.toLowerCase().includes(seg.toLowerCase())))
      .join(', ');
    const hasTax = (inv.cgst_paise || 0) + (inv.sgst_paise || 0) + (inv.igst_paise || 0) > 0;
    const payments = printInv.payments ?? [];
    const creditNotes = printInv.credit_notes ?? [];

    return (
      <div>
        <div className="no-print" style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
          <button type="button" className="btn btn-primary" onClick={() => window.print()}><Printer size={14} /> Print receipt / bill</button>
          <button type="button" className="btn" onClick={() => setPrintInv(null)}><ArrowLeft size={14} /> Back to billing</button>
        </div>

        <div className="print-sheet">
          {/* 1. Clinic Letterhead & Document Identity */}
          <div className="print-letterhead">
            <div className="print-brand-row">
              <div className="print-brand-box">{me.clinic.logo_text || 'TS'}</div>
              <div>
                <h2 style={{ margin: 0, fontSize: 18, color: '#1a1a18' }}>{me.clinic.clinic_name}</h2>
                <div style={{ fontSize: 12, fontWeight: 600, color: '#333' }}>{br?.name || inv.seller.branch}</div>
                {branchAddress && <div style={{ fontSize: 11.5, color: '#555' }}>{branchAddress}</div>}
                <div style={{ fontSize: 11.5, color: '#555' }}>
                  {br?.phone ? `Ph: ${br.phone}` : ''}
                  {br?.phone && br?.email ? ' · ' : ''}
                  {br?.email ? br.email : ''}
                </div>
                <div className="mono" style={{ fontSize: 11, color: '#333', marginTop: 2 }}>
                  GSTIN: {br?.gstin || inv.seller.gstin || '—'} (Illustrative Demo)
                </div>
              </div>
            </div>

            <div style={{ textAlign: 'right', minWidth: 200 }}>
              <div style={{ fontSize: 17, fontWeight: 700, color: '#2c3a61', letterSpacing: '0.03em' }}>{docHeading}</div>
              <div className="mono" style={{ fontSize: 12.5, fontWeight: 600, marginTop: 2 }}>{inv.invoice_number}</div>
              <div style={{ fontSize: 11.5, color: '#444', marginTop: 3 }}>
                <div>Date: <strong className="tabular">{formatDateIN(inv.invoice_date)}</strong></div>
                {inv.due_date && <div>Due Date: <span className="tabular">{formatDateIN(inv.due_date)}</span></div>}
                {inv.financial_year && <div>FY: <span className="mono">{inv.financial_year}</span></div>}
              </div>
              <span className={`print-doc-badge ${statusKey}`}>{statusLabel}</span>
            </div>
          </div>

          {/* 2. Ordered Patient & Billing Details */}
          <div className="print-meta-grid print-keep-together">
            <div className="print-meta-card">
              <div className="print-meta-label">Bill To — Patient Details</div>
              <div style={{ fontSize: 13.5, fontWeight: 700, color: '#111' }}>
                {pt?.full_name || inv.buyer.name}
              </div>
              {pt?.patient_number && (
                <div>Patient ID: <strong className="mono">{pt.patient_number}</strong></div>
              )}
              {(pt?.phone || inv.buyer.phone) && (
                <div>Mobile: <span className="tabular">{pt?.phone || inv.buyer.phone}</span></div>
              )}
              {pt?.email && <div>Email: {pt.email}</div>}
              {patientAddress && <div>Address: {patientAddress}</div>}
              {pt?.guardian_name && (
                <div>Guardian ({pt.guardian_relation || 'parent'}): {pt.guardian_name}</div>
              )}
            </div>

            <div className="print-meta-card">
              <div className="print-meta-label">Supply &amp; Document Details</div>
              <div>Place of Supply: <strong>{inv.place_of_supply_state || br?.state || 'Maharashtra'} ({inv.place_of_supply_code || br?.state_code || '27'})</strong></div>
              <div>Branch Code: <span className="mono">{br?.code || '—'}</span></div>
              <div>Document Type: {inv.doc_type === 'tax_invoice' ? 'GST Tax Invoice' : 'Bill of Supply (Exempt Healthcare)'}</div>
              {inv.created_by_name && <div>Prepared By: {inv.created_by_name}</div>}
              <div>Printed On: <span className="tabular">{formatDateTimeIN()}</span></div>
            </div>
          </div>

          {/* 3. Ordered Line Items Table */}
          <table className="cb-table">
            <thead>
              <tr>
                <th style={{ width: 32, textAlign: 'center' }}>#</th>
                <th>Description / Service</th>
                <th style={{ width: 64 }}>Tooth</th>
                <th style={{ width: 68 }}>HSN/SAC</th>
                <th style={{ width: 42, textAlign: 'right' }}>Qty</th>
                <th style={{ width: 82, textAlign: 'right' }}>Rate</th>
                <th style={{ width: 86, textAlign: 'right' }}>Taxable / Exempt</th>
                <th style={{ width: 80, textAlign: 'right' }}>GST</th>
                <th style={{ width: 88, textAlign: 'right' }}>Amount</th>
              </tr>
            </thead>
            <tbody>
              {printInv.items.map((it, idx) => {
                const qty = (it.quantity_milli ?? 1000) / 1000;
                const lineGst = (it.cgst_paise ?? 0) + (it.sgst_paise ?? 0) + (it.igst_paise ?? 0);
                const totalRateBps = (it.cgst_bps ?? 0) + (it.sgst_bps ?? 0) + (it.igst_bps ?? 0);
                const baseVal = (it.taxable_paise ?? 0) > 0 ? (it.taxable_paise ?? 0) : (it.exempt_paise ?? it.line_total_paise);
                return (
                  <tr key={it.id}>
                    <td className="tabular" style={{ textAlign: 'center' }}>{idx + 1}</td>
                    <td>
                      <div style={{ fontWeight: 600 }}>{it.description}</div>
                      {it.provider_name && (
                        <div style={{ fontSize: 10.5, color: '#555' }}>Doctor: {it.provider_name}</div>
                      )}
                    </td>
                    <td className="mono">{it.tooth_label || '—'}</td>
                    <td className="mono">{it.hsn_sac || '—'}</td>
                    <td className="tabular text-right">{Number.isInteger(qty) ? qty : qty.toFixed(2)}</td>
                    <td className="tabular text-right">{formatINR(it.unit_rate_paise ?? it.line_total_paise)}</td>
                    <td className="tabular text-right">
                      {formatINR(baseVal)}
                      <div style={{ fontSize: 9.5, color: '#666' }}>{it.tax_treatment === 'taxable' ? 'Taxable' : 'Exempt'}</div>
                    </td>
                    <td className="tabular text-right">
                      {lineGst > 0 ? (
                        <>
                          {formatINR(lineGst)}
                          <div style={{ fontSize: 9.5, color: '#666' }}>{(totalRateBps / 100).toFixed(0)}%</div>
                        </>
                      ) : (
                        <span style={{ color: '#666' }}>0%</span>
                      )}
                    </td>
                    <td className="tabular text-right" style={{ fontWeight: 600 }}>{formatINR(it.line_total_paise)}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>

          {/* 4. Amount in Words + Tax Breakdown & Ordered Totals */}
          <div className="print-totals-grid print-keep-together">
            <div>
              <div className="print-meta-card" style={{ marginBottom: 10 }}>
                <div className="print-meta-label">Total Invoice Amount in Words</div>
                <div style={{ fontWeight: 600, color: '#111' }}>{amountInWordsINR(inv.total_paise)}</div>
              </div>
              {hasTax && (
                <div className="print-meta-card" style={{ marginBottom: 10 }}>
                  <div className="print-meta-label">GST Summary (Illustrative Demo Tax Profiles)</div>
                  <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 4, fontSize: 11.5 }}>
                    <span>Taxable Value: <strong className="tabular">{formatINR(inv.taxable_paise ?? 0)}</strong></span>
                    <span>Exempt Value: <strong className="tabular">{formatINR(inv.exempt_paise ?? 0)}</strong></span>
                    <span>CGST: <strong className="tabular">{formatINR(inv.cgst_paise)}</strong></span>
                    <span>SGST: <strong className="tabular">{formatINR(inv.sgst_paise)}</strong></span>
                    {(inv.igst_paise ?? 0) > 0 && <span>IGST: <strong className="tabular">{formatINR(inv.igst_paise)}</strong></span>}
                  </div>
                </div>
              )}
              {inv.notes && (
                <div style={{ fontSize: 11.5, color: '#444' }}>
                  <strong>Note:</strong> {inv.notes}
                </div>
              )}
            </div>

            <table className="print-totals-table">
              <tbody>
                <tr>
                  <td>Subtotal</td>
                  <td className="text-right tabular">{formatINR(inv.subtotal_paise)}</td>
                </tr>
                {inv.discount_paise > 0 && (
                  <tr>
                    <td>Discount</td>
                    <td className="text-right tabular">−{formatINR(inv.discount_paise)}</td>
                  </tr>
                )}
                {(inv.exempt_paise ?? 0) > 0 && (
                  <tr>
                    <td>Exempt Healthcare Charges</td>
                    <td className="text-right tabular">{formatINR(inv.exempt_paise)}</td>
                  </tr>
                )}
                {(inv.taxable_paise ?? 0) > 0 && (
                  <tr>
                    <td>Taxable Value</td>
                    <td className="text-right tabular">{formatINR(inv.taxable_paise)}</td>
                  </tr>
                )}
                {inv.cgst_paise > 0 && (
                  <tr>
                    <td>CGST</td>
                    <td className="text-right tabular">{formatINR(inv.cgst_paise)}</td>
                  </tr>
                )}
                {inv.sgst_paise > 0 && (
                  <tr>
                    <td>SGST</td>
                    <td className="text-right tabular">{formatINR(inv.sgst_paise)}</td>
                  </tr>
                )}
                {(inv.igst_paise ?? 0) > 0 && (
                  <tr>
                    <td>IGST</td>
                    <td className="text-right tabular">{formatINR(inv.igst_paise)}</td>
                  </tr>
                )}
                {(inv.round_off_paise ?? 0) !== 0 && (
                  <tr>
                    <td>Round-off</td>
                    <td className="text-right tabular">{formatINR(inv.round_off_paise)}</td>
                  </tr>
                )}
                <tr className="grand">
                  <td>Grand Total</td>
                  <td className="text-right tabular">{formatINR(inv.total_paise)}</td>
                </tr>
                <tr>
                  <td>Advance Applied</td>
                  <td className="text-right tabular">{formatINR(inv.allocated_advance_paise)}</td>
                </tr>
                <tr>
                  <td>Payments Received</td>
                  <td className="text-right tabular">{formatINR(inv.paid_paise)}</td>
                </tr>
                {(inv.credited_paise ?? 0) > 0 && (
                  <tr>
                    <td>Credit Notes Applied</td>
                    <td className="text-right tabular">{formatINR(inv.credited_paise)}</td>
                  </tr>
                )}
                <tr className="balance">
                  <td>Balance Due</td>
                  <td className="text-right tabular">{formatINR(inv.balance_paise)}</td>
                </tr>
              </tbody>
            </table>
          </div>

          {/* 5. Ordered Payment & Advance Allocation History */}
          {payments.length > 0 && (
            <div className="print-keep-together" style={{ marginTop: 16 }}>
              <div className="print-meta-label" style={{ marginBottom: 4 }}>Payments &amp; Advances Applied (Chronological)</div>
              <table className="cb-table">
                <thead>
                  <tr>
                    <th style={{ width: 32, textAlign: 'center' }}>#</th>
                    <th>Receipt #</th>
                    <th>Date</th>
                    <th>Type</th>
                    <th>Mode</th>
                    <th>Reference / UTR</th>
                    <th className="text-right">Amount</th>
                  </tr>
                </thead>
                <tbody>
                  {payments.map((p, i) => (
                    <tr key={`${p.receipt_number}-${i}`}>
                      <td className="tabular" style={{ textAlign: 'center' }}>{i + 1}</td>
                      <td className="mono">{p.receipt_number}</td>
                      <td className="tabular">{formatDateIN(p.date)}</td>
                      <td>{p.kind === 'advance_applied' ? 'Advance Allocated' : 'Direct Payment'}</td>
                      <td>{p.payment_mode}</td>
                      <td className="mono">{p.reference_no || '—'}</td>
                      <td className="tabular text-right" style={{ fontWeight: 600 }}>{formatINR(p.amount_paise)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}

          {creditNotes.length > 0 && (
            <div className="print-keep-together" style={{ marginTop: 12 }}>
              <div className="print-meta-label" style={{ marginBottom: 4 }}>Credit Notes</div>
              <table className="cb-table">
                <thead>
                  <tr>
                    <th>Credit Note #</th>
                    <th>Date</th>
                    <th>Reason</th>
                    <th className="text-right">Amount</th>
                  </tr>
                </thead>
                <tbody>
                  {creditNotes.map((cn) => (
                    <tr key={cn.credit_note_number}>
                      <td className="mono">{cn.credit_note_number}</td>
                      <td className="tabular">{formatDateIN(cn.note_date)}</td>
                      <td>{cn.reason}</td>
                      <td className="tabular text-right">{formatINR(cn.amount_paise)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}

          {/* 6. Signatory & Stationery Footer */}
          <div className="print-sign-row print-keep-together">
            <div style={{ maxWidth: 460 }}>
              <div style={{ fontWeight: 600, color: '#222' }}>{me.clinic.clinic_name}</div>
              <div>Financial document — sensitive clinical notes and diagnoses are intentionally omitted from bills &amp; receipts.</div>
              <div style={{ fontSize: 10.5, color: '#666', marginTop: 2 }}>Fictional demo stationery · Subject to local jurisdiction.</div>
            </div>
            <div className="print-sign-box">
              <div className="print-sign-line">For {me.clinic.clinic_name}</div>
              <div style={{ fontSize: 10.5, color: '#666' }}>Authorized Signatory / Billing Desk</div>
            </div>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div>
      {data && (
        <div className="summary-strip">
          <div className="summary-cell">
            <div className="summary-label"><Receipt size={12} /> Invoiced</div>
            <div className="summary-value">{formatINR(data.summary.invoiced_total_paise)}</div>
          </div>
          <div className="summary-cell">
            <div className="summary-label"><Wallet size={12} /> Collections (Net)</div>
            <div className="summary-value">{formatINR(data.summary.receipts_net_total_paise)}</div>
          </div>
          <div className="summary-cell">
            <div className="summary-label"><AlertCircle size={12} /> Receivable Due</div>
            <div className="summary-value">{formatINR(data.summary.outstanding_balance_paise)}</div>
          </div>
          <div className="summary-cell">
            <div className="summary-label"><IndianRupee size={12} /> Unallocated Advances</div>
            <div className="summary-value">{formatINR(data.summary.unallocated_advance_paise)}</div>
          </div>
        </div>
      )}

      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: 10, marginBottom: 12 }}>
        <div className="tabs" style={{ margin: 0, border: 'none' }}>
          <button type="button" className={`tab-btn ${tab === 'invoices' ? 'active' : ''}`} onClick={() => setTab('invoices')}>
            <FileText size={14} /> Invoices ({data?.invoices.length || 0})
          </button>
          <button type="button" className={`tab-btn ${tab === 'receipts' ? 'active' : ''}`} onClick={() => setTab('receipts')}>
            <ReceiptIndianRupee size={14} /> Receipts ({data?.receipts.length || 0})
          </button>
          <button type="button" className={`tab-btn ${tab === 'unbilled' ? 'active' : ''}`} onClick={() => setTab('unbilled')}>
            <Clock size={14} /> Unbilled Stages ({data?.unbilled_stages.length || 0})
          </button>
        </div>
        <div style={{ display: 'flex', gap: 8 }}>
          {me.user.has_billing_write && (
            <button type="button" className="btn btn-primary" onClick={() => { setRcpType('advance'); setAdvOpen(true); }}>
              <Plus size={14} /> Record payment / advance
            </button>
          )}
          {['clinic_owner', 'billing'].includes(me.user.role) && (
            <button type="button" className="btn" onClick={closeDay}><CalendarCheck size={14} /> Daily closing</button>
          )}
        </div>
      </div>

      {tab === 'invoices' && data && (
        <div className="table-wrap">
          <table className="cb-table">
            <thead>
              <tr><th>Number</th><th>Date</th><th>Patient</th><th className="text-right">Total</th><th className="text-right">Balance Due</th><th>Status</th><th>Actions</th></tr>
            </thead>
            <tbody>
              {data.invoices.map((inv) => {
                const hasAdv = data.receipts.some((r) => r.patient_id === inv.patient_id && r.receipt_type === 'advance' && r.unallocated_paise > 0);
                return (
                  <tr key={inv.id}>
                    <td className="mono">{inv.invoice_number}</td>
                    <td className="tabular">{formatDateIN(inv.invoice_date)}</td>
                    <td>{inv.patient_name}</td>
                    <td className="text-right tabular">{formatINR(inv.total_paise)}</td>
                    <td className="text-right tabular" style={{ fontWeight: inv.balance_paise > 0 ? 700 : 400 }}>{formatINR(inv.balance_paise)}</td>
                    <td><StatusBadge status={inv.status} /></td>
                    <td style={{ display: 'flex', gap: 5, flexWrap: 'wrap' }}>
                      <button type="button" className="btn btn-sm" onClick={() => openPrint(inv.id)}><Printer size={12} /> Print</button>
                      <button type="button" className="btn btn-sm" onClick={() => onTrace('invoice', inv.id)}><GitBranch size={12} /> Trace</button>
                      {inv.balance_paise > 0 && hasAdv && (
                        <button type="button" className="btn btn-sm btn-primary" onClick={() => allocateFirstAdvance(inv)}><ArrowDownToLine size={12} /> Apply advance</button>
                      )}
                      {inv.balance_paise > 0 && (
                        <button type="button" className="btn btn-sm" onClick={() => {
                          setRcpPatient(inv.patient_id);
                          setRcpType('invoice_payment');
                          setRcpInvoiceId(inv.id);
                          setRcpAmt(String(inv.balance_paise / 100));
                          setRcpMode('CASH');
                          setAdvOpen(true);
                        }}><IndianRupee size={12} /> Collect</button>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {tab === 'receipts' && data && (
        <div className="table-wrap">
          <table className="cb-table">
            <thead>
              <tr><th>Receipt</th><th>Date</th><th>Patient</th><th>Type</th><th>Mode</th><th className="text-right">Amount</th><th className="text-right">Unallocated</th><th>Trace</th></tr>
            </thead>
            <tbody>
              {data.receipts.map((r) => (
                <tr key={r.id}>
                  <td className="mono">{r.receipt_number}</td>
                  <td className="tabular">{formatDateIN(r.receipt_date)}</td>
                  <td>{r.patient_name}</td>
                  <td>{r.receipt_type === 'advance' ? 'Advance Deposit' : 'Invoice Payment'}</td>
                  <td>{r.payment_mode} {r.reference_no && <span className="text-muted mono">{r.reference_no}</span>}</td>
                  <td className="text-right tabular">{formatINR(r.amount_paise)}</td>
                  <td className="text-right tabular">{formatINR(r.unallocated_paise)}</td>
                  <td><button type="button" className="btn btn-sm" onClick={() => onTrace('receipt', r.id)}><GitBranch size={12} /> Trace</button></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {tab === 'unbilled' && data && (
        <div className="table-wrap">
          <table className="cb-table">
            <thead>
              <tr><th>Plan</th><th>Patient</th><th>Stage</th><th>Tooth</th><th className="text-right">Fee</th><th>Work</th><th>Action</th></tr>
            </thead>
            <tbody>
              {data.unbilled_stages.map((u) => (
                <tr key={u.plan_item_id}>
                  <td className="mono">{u.plan_number}</td>
                  <td>{u.patient_name}</td>
                  <td>{u.stage_label}: {u.procedure_name}</td>
                  <td className="mono">{u.tooth_fdi}</td>
                  <td className="text-right tabular">{formatINR(u.amount_paise)}</td>
                  <td><span className="badge badge-neutral">{u.work_status}</span></td>
                  <td>
                    <button type="button" className="btn btn-sm btn-primary" onClick={() => billStage(u)}><Receipt size={12} /> Raise bill</button>
                  </td>
                </tr>
              ))}
              {data.unbilled_stages.length === 0 && (
                <tr><td colSpan={7} className="text-muted">No unbilled accepted stages pending.</td></tr>
              )}
            </tbody>
          </table>
        </div>
      )}

      {advOpen && (
        <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Record receipt">
          <form className="cb-modal" onSubmit={submitReceipt}>
            <div className="cb-modal-header">
              <strong className="cb-icon-title"><ReceiptIndianRupee size={15} /> {rcpType === 'advance' ? 'Collect Advance Deposit' : 'Record Invoice Payment'}</strong>
              <button type="button" className="btn btn-sm" onClick={() => setAdvOpen(false)}><X size={14} /> Close</button>
            </div>
            <div className="cb-modal-body">
              <div className="field">
                <label>Patient</label>
                <select className="select" value={rcpPatient} onChange={(e) => setRcpPatient(e.target.value)} disabled={rcpType === 'invoice_payment'}>
                  {patients.map((p) => <option key={p.id} value={p.id}>{p.full_name} ({p.patient_number})</option>)}
                </select>
              </div>
              <div className="form-row">
                <div className="field">
                  <label>Payment mode</label>
                  <select className="select" value={rcpMode} onChange={(e) => setRcpMode(e.target.value)}>
                    <option value="UPI">UPI</option>
                    <option value="CASH">Cash</option>
                    <option value="CARD">Card</option>
                    <option value="BANK_TRANSFER">NEFT / IMPS</option>
                  </select>
                </div>
                <div className="field">
                  <label>Amount (₹)</label>
                  <input className="input tabular" value={rcpAmt} onChange={(e) => setRcpAmt(e.target.value)} required />
                </div>
              </div>
              <div className="field">
                <label>Reference / UTR (optional)</label>
                <input className="input" value={rcpRef} onChange={(e) => setRcpRef(e.target.value)} placeholder="e.g. UPI-DEMO-1234" />
              </div>
            </div>
            <div className="cb-modal-footer">
              <button type="button" className="btn" onClick={() => setAdvOpen(false)}>Cancel</button>
              <button type="submit" className="btn btn-primary">Post receipt</button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
