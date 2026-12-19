/**
 * Indian formatting helpers: INR with lakh/crore grouping, DD-MM-YYYY dates, paise conversion.
 * Never uses binary float math for authoritative calculations (display/parsing only).
 */

export function formatINR(paise: number | undefined | null): string {
  const value = typeof paise === 'number' && Number.isFinite(paise) ? Math.round(paise) : 0;
  const neg = value < 0;
  const abs = Math.abs(value);
  const rupees = Math.floor(abs / 100);
  const rem = abs % 100;
  const s = String(rupees);
  let grouped = s;
  if (s.length > 3) {
    const last3 = s.slice(-3);
    const rest = s.slice(0, -3);
    const chunks: string[] = [];
    for (let i = rest.length; i > 0; i -= 2) {
      chunks.unshift(rest.slice(Math.max(0, i - 2), i));
    }
    grouped = `${chunks.join(',')},${last3}`;
  }
  const p = String(rem).padStart(2, '0');
  return `${neg ? '-' : ''}₹${grouped}.${p}`;
}

export function parseINRToPaise(input: string): number | null {
  const clean = input.replace(/[₹,\s]/g, '');
  if (!clean) return null;
  if (!/^\d+(\.\d{1,2})?$/.test(clean)) return null;
  const [r, p = ''] = clean.split('.');
  const rupees = parseInt(r, 10);
  const paise = p.length === 0 ? 0 : p.length === 1 ? parseInt(p, 10) * 10 : parseInt(p, 10);
  return rupees * 100 + paise;
}

export function formatDateIN(iso: string | undefined | null): string {
  if (!iso) return '—';
  const datePart = iso.slice(0, 10);
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(datePart);
  if (!m) return iso;
  return `${m[3]}-${m[2]}-${m[1]}`;
}

export function todayISO(): string {
  // Asia/Kolkata (+05:30)
  const now = new Date();
  const ist = new Date(now.getTime() + (5.5 * 60 + now.getTimezoneOffset()) * 60000);
  const y = ist.getFullYear();
  const mo = String(ist.getMonth() + 1).padStart(2, '0');
  const d = String(ist.getDate()).padStart(2, '0');
  return `${y}-${mo}-${d}`;
}

export function formatDateTimeIN(date: Date = new Date()): string {
  const ist = new Date(date.getTime() + (5.5 * 60 + date.getTimezoneOffset()) * 60000);
  const d = String(ist.getDate()).padStart(2, '0');
  const mo = String(ist.getMonth() + 1).padStart(2, '0');
  const y = ist.getFullYear();
  const hh = String(ist.getHours()).padStart(2, '0');
  const mm = String(ist.getMinutes()).padStart(2, '0');
  return `${d}-${mo}-${y}, ${hh}:${mm} IST`;
}

const ONES = [
  '', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine',
  'Ten', 'Eleven', 'Twelve', 'Thirteen', 'Fourteen', 'Fifteen', 'Sixteen',
  'Seventeen', 'Eighteen', 'Nineteen',
];
const TENS = ['', '', 'Twenty', 'Thirty', 'Forty', 'Fifty', 'Sixty', 'Seventy', 'Eighty', 'Ninety'];

function twoDigitsToWords(n: number): string {
  if (n < 20) return ONES[n];
  const t = Math.floor(n / 10);
  const o = n % 10;
  return o ? `${TENS[t]} ${ONES[o]}` : TENS[t];
}

function intToIndianWords(n: number): string {
  if (n === 0) return 'Zero';
  const parts: string[] = [];
  const crore = Math.floor(n / 10000000);
  let rem = n % 10000000;
  if (crore > 0) parts.push(`${intToIndianWords(crore)} Crore`);
  const lakh = Math.floor(rem / 100000);
  rem %= 100000;
  if (lakh > 0) parts.push(`${twoDigitsToWords(lakh)} Lakh`);
  const thousand = Math.floor(rem / 1000);
  rem %= 1000;
  if (thousand > 0) parts.push(`${twoDigitsToWords(thousand)} Thousand`);
  const hundred = Math.floor(rem / 100);
  rem %= 100;
  if (hundred > 0) parts.push(`${ONES[hundred]} Hundred`);
  if (rem > 0) parts.push(twoDigitsToWords(rem));
  return parts.join(' ');
}

export function amountInWordsINR(paise: number | undefined | null): string {
  const value = typeof paise === 'number' && Number.isFinite(paise) ? Math.abs(Math.round(paise)) : 0;
  const rupees = Math.floor(value / 100);
  const p = value % 100;
  const negPrefix = (paise ?? 0) < 0 ? 'Minus ' : '';
  const rWords = `${negPrefix}Rupees ${intToIndianWords(rupees)}`;
  if (p === 0) return `${rWords} Only`;
  return `${rWords} and ${twoDigitsToWords(p)} Paise Only`;
}

export function statusBadgeMeta(status: string): { cls: string; symbol: string; label: string } {
  switch (status) {
    case 'scheduled': return { cls: 'badge-neutral', symbol: '○', label: 'Scheduled' };
    case 'confirmed': return { cls: 'badge-info', symbol: '◐', label: 'Confirmed' };
    case 'arrived': return { cls: 'badge-info', symbol: '●', label: 'Arrived' };
    case 'in_chair': return { cls: 'badge-indigo', symbol: '◆', label: 'In chair' };
    case 'checked_out': return { cls: 'badge-ok', symbol: '✓', label: 'Checked out' };
    case 'completed': return { cls: 'badge-ok', symbol: '✓', label: 'Completed' };
    case 'paid': return { cls: 'badge-ok', symbol: '✓', label: 'Paid' };
    case 'signed': return { cls: 'badge-ok', symbol: '✔', label: 'Signed' };
    case 'accepted': return { cls: 'badge-ok', symbol: '✓', label: 'Accepted' };
    case 'released': return { cls: 'badge-ok', symbol: '✓', label: 'Released' };
    case 'part_paid': return { cls: 'badge-warn', symbol: '◔', label: 'Part paid' };
    case 'partially_accepted': return { cls: 'badge-warn', symbol: '◔', label: 'Partial' };
    case 'draft': return { cls: 'badge-warn', symbol: '✎', label: 'Draft' };
    case 'issued': return { cls: 'badge-warn', symbol: '!', label: 'Unpaid' };
    case 'no_show': return { cls: 'badge-danger', symbol: '✕', label: 'No-show' };
    case 'cancelled': return { cls: 'badge-danger', symbol: '✕', label: 'Cancelled' };
    case 'blocked_failed': return { cls: 'badge-danger', symbol: '⊘', label: 'Blocked (Fail)' };
    case 'refused': return { cls: 'badge-danger', symbol: '✕', label: 'Refused' };
    case 'opted_out': return { cls: 'badge-neutral', symbol: '⊘', label: 'Opted out' };
    case 'queued_preview': return { cls: 'badge-info', symbol: '✉', label: 'Preview queued' };
    case 'in_progress': return { cls: 'badge-indigo', symbol: '◐', label: 'In progress' };
    case 'remake': return { cls: 'badge-danger', symbol: '↻', label: 'Remake' };
    case 'received': return { cls: 'badge-ok', symbol: '✓', label: 'Received' };
    case 'overdue': return { cls: 'badge-danger', symbol: '▲', label: 'Overdue' };
    default: return { cls: 'badge-neutral', symbol: '·', label: status.replace(/_/g, ' ') };
  }
}

export function formatRoleLabel(role: string): string {
  const map: Record<string, string> = {
    clinic_owner: 'Clinic Owner',
    dentist: 'Dentist',
    assistant: 'Assistant',
    receptionist: 'Receptionist',
    billing: 'Billing Desk',
    auditor: 'Auditor',
    admin_only: 'Admin Only',
    buyer: 'Clinic Buyer',
    vendor: 'Vendor (Demo)',
  };
  return map[role] ?? role;
}
