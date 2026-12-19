import { useEffect, useState } from 'react';
import { apiRequest, ApiClientError } from '../api/client';
import { AlertCircle, GitBranch, History, Lock, X } from 'lucide-react';
import { formatDateIN } from '../utils/format';
import { StatusBadge } from './StatusBadge';

interface TraceNode {
  node_type: string;
  id: string;
  label: string;
  subtitle: string;
  timestamp: string;
  actor: string;
  status: string;
  restricted: boolean;
}

interface AuditEv {
  id: string;
  actor_name: string;
  actor_role: string;
  entity_type: string;
  action: string;
  reason: string;
  created_at: string;
}

export function TraceModal({
  entityType,
  entityId,
  onClose,
}: {
  entityType: string;
  entityId: string;
  onClose: () => void;
}) {
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [data, setData] = useState<{
    clinical_visibility: boolean;
    nodes: TraceNode[];
    audit_events: AuditEv[];
    note: string;
  } | null>(null);

  useEffect(() => {
    setLoading(true);
    apiRequest<{
      clinical_visibility: boolean;
      nodes: TraceNode[];
      audit_events: AuditEv[];
      note: string;
    }>(`/trace/${entityType}/${entityId}`)
      .then((res) => setData(res))
      .catch((e: unknown) => {
        setError(e instanceof ApiClientError ? e.detail.message : 'Unable to load trace.');
      })
      .finally(() => setLoading(false));
  }, [entityType, entityId]);

  return (
    <div className="cb-modal-backdrop" role="dialog" aria-modal="true" aria-label="Record Trace">
      <div className="cb-modal cb-modal-wide">
        <div className="cb-modal-header">
          <div>
            <strong className="cb-icon-title"><GitBranch size={15} /> Bidirectional Traceability</strong>
            <div className="text-muted mono" style={{ fontSize: 11.5 }}>
              {entityType} · {entityId.slice(0, 12)}…
            </div>
          </div>
          <button className="btn btn-sm" onClick={onClose} aria-label="Close trace">
            <X size={15} /> Close
          </button>
        </div>
        <div className="cb-modal-body">
          {loading && <p className="text-muted">Tracing linked records…</p>}
          {error && (
            <div className="callout callout-danger cb-callout-row">
              <AlertCircle size={15} />
              <span>{error}</span>
            </div>
          )}
          {data && (
            <>
              {!data.clinical_visibility && (
                <div className="callout callout-warn">
                  <Lock size={13} style={{ verticalAlign: -2, marginRight: 6 }} />
                  Field-level privacy active: clinical record text is hidden for your role.
                </div>
              )}
              <h4 className="cb-icon-title" style={{ margin: '0 0 8px', fontSize: 13 }}>
                <GitBranch size={14} /> Linked Record Chain
              </h4>
              <div className="table-wrap" style={{ marginBottom: 16 }}>
                <table className="cb-table">
                  <thead>
                    <tr>
                      <th>Type</th>
                      <th>Reference</th>
                      <th>Actor</th>
                      <th>Status</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.nodes.map((n, idx) => {
                      return (
                        <tr key={`${n.node_type}-${n.id}-${idx}`}>
                          <td className="mono">{n.node_type}</td>
                          <td>
                            <div style={{ fontWeight: 600 }}>
                              {n.restricted && <Lock size={12} style={{ marginRight: 5, verticalAlign: -1 }} />}
                              {n.label}
                            </div>
                            <div className="text-muted" style={{ fontSize: 12 }}>{n.subtitle}</div>
                          </td>
                          <td>{n.actor || '—'}</td>
                          <td>
                            <StatusBadge status={n.status} />
                          </td>
                        </tr>
                      );
                    })}
                    {data.nodes.length === 0 && (
                      <tr><td colSpan={4} className="text-muted">No linked records found.</td></tr>
                    )}
                  </tbody>
                </table>
              </div>

              <h4 className="cb-icon-title" style={{ margin: '0 0 8px', fontSize: 13 }}>
                <History size={14} /> Append-Only Audit Trail
              </h4>
              <div className="table-wrap">
                <table className="cb-table">
                  <thead>
                    <tr>
                      <th>Date</th>
                      <th>Actor</th>
                      <th>Action</th>
                      <th>Reason</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.audit_events.map((ev) => (
                      <tr key={ev.id}>
                        <td className="tabular">{formatDateIN(ev.created_at)}</td>
                        <td>
                          {ev.actor_name} <span className="text-muted">({ev.actor_role})</span>
                        </td>
                        <td className="mono">{ev.action}</td>
                        <td>{ev.reason}</td>
                      </tr>
                    ))}
                    {data.audit_events.length === 0 && (
                      <tr><td colSpan={4} className="text-muted">No audit entries for this record yet.</td></tr>
                    )}
                  </tbody>
                </table>
              </div>
            </>
          )}
        </div>
        <div className="cb-modal-footer">
          <button className="btn btn-primary" onClick={onClose}>Back to view</button>
        </div>
      </div>
    </div>
  );
}
