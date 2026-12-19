import { useEffect, useState } from 'react';
import { ArrowLeft, Activity, Clock, ShieldCheck, Ticket, Tv, UserRound } from 'lucide-react';
import { apiRequest } from '../api/client';
import { formatDateIN } from '../utils/format';
import { DentalChairMiniIcon, getChairAccent } from '../components/DentalChairIcon';
import { StatusBadge } from '../components/StatusBadge';

export function WaitingDisplayPage({ onBack }: { onBack: () => void }) {
  const [data, setData] = useState<{ date: string; items: { token: string; initials: string; chair: string; status: string; slot: string }[] } | null>(null);

  useEffect(() => {
    const fetchBoard = () => {
      apiRequest<{ date: string; items: { token: string; initials: string; chair: string; status: string; slot: string }[] }>(
        '/appointments/waiting-display',
      ).then(setData).catch(() => {});
    };
    fetchBoard();
    const t = window.setInterval(fetchBoard, 15000);
    return () => window.clearInterval(t);
  }, []);

  return (
    <div style={{ maxWidth: 920, margin: '0 auto' }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 16 }}>
        <div>
          <h2 className="cb-icon-title" style={{ margin: 0, gap: 8 }}>
            <Tv size={20} style={{ color: 'var(--accent-indigo)' }} />
            <span>Privacy-Safe Waiting Room Display</span>
          </h2>
          <div className="text-muted cb-meta-item" style={{ fontSize: 13, marginTop: 3 }}>
            <ShieldCheck size={13} />
            Tokens and initials only · Full names, phone numbers, and clinical reasons are never shown.
          </div>
        </div>
        <button type="button" className="btn" onClick={onBack}><ArrowLeft size={14} /> Back to schedule</button>
      </div>

      <div className="table-wrap">
        <table className="cb-table" style={{ fontSize: 16 }}>
          <thead>
            <tr>
              <th><span className="cb-th-inner"><Ticket size={13} /> Token</span></th>
              <th><span className="cb-th-inner"><UserRound size={13} /> Patient Initials</span></th>
              <th><span className="cb-th-inner"><Clock size={13} /> Slot</span></th>
              <th><span className="cb-th-inner"><DentalChairMiniIcon size={14} /> Chair</span></th>
              <th><span className="cb-th-inner"><Activity size={13} /> Status</span></th>
            </tr>
          </thead>
          <tbody>
            {data?.items.map((item) => {
              const accent = getChairAccent(item.chair);
              return (
                <tr key={item.token}>
                  <td className="mono" style={{ fontWeight: 700, fontSize: 18 }}>{item.token}</td>
                  <td>{item.initials}</td>
                  <td className="tabular">{item.slot}</td>
                  <td>
                    <span
                      className="cb-chair-chip"
                      style={{ background: accent.pillBg, color: accent.pillColor, borderColor: accent.pillBorder }}
                    >
                      <DentalChairMiniIcon size={13} />
                      {item.chair}
                    </span>
                  </td>
                  <td>
                    <StatusBadge status={item.status} style={{ fontSize: 13 }} />
                  </td>
                </tr>
              );
            })}
            {(!data || data.items.length === 0) && (
              <tr><td colSpan={5} className="text-muted">No active waiting tokens for {formatDateIN(data?.date)}.</td></tr>
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}
