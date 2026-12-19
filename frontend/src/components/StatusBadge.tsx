/**
 * Reusable status badge pairing Chairbook's semantic color classes with crisp Lucide icons
 * so users never have to rely on color or tiny ASCII glyphs alone.
 */
import {
  AlertTriangle,
  Ban,
  CheckCircle2,
  Circle,
  Clock,
  Info,
  MailCheck,
  Pencil,
  PieChart,
  PlayCircle,
  RotateCcw,
  ShieldCheck,
  XCircle,
} from 'lucide-react';
import { statusBadgeMeta } from '../utils/format';
import { DentalChairMiniIcon } from './DentalChairIcon';

export function StatusIcon({ status, size = 12 }: { status: string; size?: number }) {
  switch (status) {
    case 'scheduled':
      return <Clock size={size} />;
    case 'confirmed':
      return <CheckCircle2 size={size} />;
    case 'arrived':
      return <Info size={size} />;
    case 'in_chair':
      return <DentalChairMiniIcon size={size} />;
    case 'checked_out':
    case 'completed':
    case 'paid':
    case 'accepted':
    case 'released':
    case 'received':
      return <CheckCircle2 size={size} />;
    case 'signed':
      return <ShieldCheck size={size} />;
    case 'part_paid':
    case 'partially_accepted':
      return <PieChart size={size} />;
    case 'draft':
      return <Pencil size={size} />;
    case 'issued':
    case 'overdue':
      return <AlertTriangle size={size} />;
    case 'no_show':
    case 'cancelled':
    case 'refused':
      return <XCircle size={size} />;
    case 'blocked_failed':
    case 'opted_out':
      return <Ban size={size} />;
    case 'queued_preview':
      return <MailCheck size={size} />;
    case 'in_progress':
      return <PlayCircle size={size} />;
    case 'remake':
      return <RotateCcw size={size} />;
    default:
      return <Circle size={size - 1} />;
  }
}

export function StatusBadge({
  status,
  label,
  style,
}: {
  status: string;
  label?: string;
  style?: React.CSSProperties;
}) {
  const sm = statusBadgeMeta(status);
  return (
    <span className={`badge ${sm.cls}`} style={style}>
      <StatusIcon status={status} size={style?.fontSize === 10.5 ? 11 : 12} />
      <span>{label ?? sm.label}</span>
    </span>
  );
}
