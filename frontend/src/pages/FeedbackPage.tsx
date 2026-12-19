import { useCallback, useEffect, useState } from 'react';
import { Puzzle, Send, Star } from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import { formatDateIN } from '../utils/format';
import { useToast } from '../components/Toast';

export function FeedbackPage() {
  const { notify } = useToast();
  const [entries, setEntries] = useState<{ id: string; patient_name: string; rating: number; category: string; comment: string; submitted_at: string }[]>([]);
  const [rating, setRating] = useState(5);
  const [comment, setComment] = useState('');

  const load = useCallback(() => {
    apiRequest<{ entries: typeof entries }>('/feedback')
      .then((r) => setEntries(r.entries))
      .catch((e: unknown) => notify(e instanceof ApiClientError ? e.detail.message : 'Module disabled or unavailable', 'error'));
  }, [notify]);

  useEffect(() => {
    load();
  }, [load]);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    try {
      await apiRequest('/feedback', { method: 'POST', body: JSON.stringify({ rating, category: 'general', comment }) });
      notify('Feedback recorded.');
      setComment('');
      load();
    } catch (err: unknown) {
      notify(err instanceof ApiClientError ? err.detail.message : 'Failed', 'error');
    }
  }

  return (
    <div>
      <div className="callout callout-info cb-callout-row">
        <Puzzle size={15} />
        <span>Tested Example Extension Module (<code>patient_feedback</code>): Demonstrates registering an independent add-on module with its own table, route, permissions, and licensing gate without forking the codebase.</span>
      </div>
      <form className="panel panel-body" onSubmit={submit} style={{ marginBottom: 14, display: 'flex', gap: 10, alignItems: 'flex-end', flexWrap: 'wrap' }}>
        <div className="field" style={{ margin: 0, width: 100 }}>
          <label>Rating</label>
          <select className="select" value={rating} onChange={(e) => setRating(Number(e.target.value))}>
            {[5, 4, 3, 2, 1].map((n) => <option key={n} value={n}>{n} / 5</option>)}
          </select>
        </div>
        <div className="field" style={{ margin: 0, flex: 1, minWidth: 220 }}>
          <label>Comment</label>
          <input className="input" value={comment} onChange={(e) => setComment(e.target.value)} required />
        </div>
        <button type="submit" className="btn btn-primary"><Send size={14} /> Add feedback</button>
      </form>
      <div className="table-wrap">
        <table className="cb-table">
          <thead><tr><th>Date</th><th>Patient</th><th>Rating</th><th>Comment</th></tr></thead>
          <tbody>
            {entries.map((en) => (
              <tr key={en.id}>
                <td className="tabular">{formatDateIN(en.submitted_at)}</td>
                <td>{en.patient_name}</td>
                <td className="tabular">
                  <span className="cb-meta-item" style={{ gap: 4, fontWeight: 600 }}>
                    <Star size={12} fill="#8c5a12" color="#8c5a12" />
                    {en.rating} / 5
                  </span>
                </td>
                <td>{en.comment}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
