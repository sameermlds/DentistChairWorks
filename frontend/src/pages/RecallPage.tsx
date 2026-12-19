import { useEffect, useState } from 'react';
import { Ban, CheckCircle2, WifiOff } from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import { formatDateIN } from '../utils/format';
import { StatusBadge } from '../components/StatusBadge';
import { useToast } from '../components/Toast';

export function RecallPage() {
  const { notify } = useToast();
  const [recalls, setRecalls] = useState<{ id: string; patient_number: string; patient_name: string; recall_type: string; due_date: string; channel: string; consented: boolean; status: string; preview_message: string; marketing_opt_out: boolean }[]>([]);

  useEffect(() => {
    apiRequest<{ recalls: typeof recalls }>('/recalls')
      .then((r) => setRecalls(r.recalls))
      .catch((e: unknown) => notify(e instanceof ApiClientError ? e.detail.message : 'Unable to load recalls', 'error'));
  }, [notify]);

  return (
    <div>
      <div className="callout callout-info cb-callout-row">
        <WifiOff size={15} />
        <span>Offline Demo Mode: Message previews are displayed locally only. No SMS, WhatsApp, or email messages are ever sent to real people. Opted-out patients are automatically suppressed.</span>
      </div>
      <div className="table-wrap">
        <table className="cb-table">
          <thead>
            <tr><th>Patient</th><th>Type</th><th>Due Date</th><th>Channel</th><th>Consent</th><th>Status</th><th>Local Preview</th></tr>
          </thead>
          <tbody>
            {recalls.map((r) => {
              return (
                <tr key={r.id}>
                  <td><strong>{r.patient_name}</strong><div className="mono text-muted" style={{ fontSize: 11 }}>{r.patient_number}</div></td>
                  <td>{r.recall_type.replace('_', ' ')}</td>
                  <td className="tabular">{formatDateIN(r.due_date)}</td>
                  <td>{r.channel}</td>
                  <td>
                    {r.consented && !r.marketing_opt_out ? (
                      <span className="badge badge-ok"><CheckCircle2 size={11} /> Consented</span>
                    ) : (
                      <span className="badge badge-danger"><Ban size={11} /> Opt-out</span>
                    )}
                  </td>
                  <td><StatusBadge status={r.status} /></td>
                  <td style={{ fontSize: 12, maxWidth: 300 }}>{r.consented ? r.preview_message : 'Suppressed — patient opted out'}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
