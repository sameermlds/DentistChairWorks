import { useCallback, useEffect, useState } from 'react';
import { AlertTriangle, CheckCircle2, Package, ShieldAlert, ShieldCheck, Thermometer } from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import { formatDateIN } from '../utils/format';
import { StatusBadge } from '../components/StatusBadge';
import { useToast } from '../components/Toast';

export function ConsumablesPage() {
  const { notify } = useToast();
  const [data, setData] = useState<{
    batches: { id: string; code: string; name: string; unit: string; batch_number: string; remaining_qty_milli: number; reorder_level_milli: number; expiry_date: string; low_stock: boolean }[];
    cycles: { id: string; cycle_number: string; autoclave_name: string; instrument_set_name: string; cycle_date: string; temperature_c: number; bi_indicator_result: string; ci_indicator_result: string; release_status: string; notes: string }[];
  } | null>(null);

  const load = useCallback(() => {
    apiRequest<typeof data>('/consumables')
      .then(setData)
      .catch((e: unknown) => notify(e instanceof ApiClientError ? e.detail.message : 'Unable to load consumables', 'error'));
  }, [notify]);

  useEffect(() => {
    load();
  }, [load]);

  async function tryRelease(id: string) {
    try {
      await apiRequest(`/consumables/cycles/${id}/release`, {
        method: 'POST',
        body: JSON.stringify({ action: 'release' }),
      });
      notify('Cycle released.');
      load();
    } catch (e: unknown) {
      notify(e instanceof ApiClientError ? e.detail.message : 'Release blocked', 'error');
    }
  }

  return (
    <div>
      <div className="callout callout-warn cb-callout-row">
        <ShieldAlert size={15} />
        <span>Demo Workflow Notice: Release of failed biological/chemical indicator sterilization cycles is blocked automatically. Document clinic-specific reprocessing SOPs with a qualified reviewer before live deployment.</span>
      </div>

      <h3 className="cb-section-heading"><Thermometer size={15} /> Sterilization Cycles</h3>
      <div className="table-wrap" style={{ marginBottom: 18 }}>
        <table className="cb-table">
          <thead>
            <tr><th>Cycle #</th><th>Autoclave / Set</th><th>Date</th><th>Temp</th><th>BI / CI</th><th>Status</th><th>Action</th></tr>
          </thead>
          <tbody>
            {data?.cycles.map((c) => {
              return (
                <tr key={c.id}>
                  <td className="mono">{c.cycle_number}</td>
                  <td><strong>{c.instrument_set_name}</strong><div className="text-muted" style={{ fontSize: 11.5 }}>{c.autoclave_name}</div></td>
                  <td className="tabular">{formatDateIN(c.cycle_date)}</td>
                  <td className="tabular">{c.temperature_c}°C</td>
                  <td>BI: <strong>{c.bi_indicator_result}</strong> · CI: <strong>{c.ci_indicator_result}</strong></td>
                  <td><StatusBadge status={c.release_status} /></td>
                  <td>
                    {c.release_status !== 'released' && (
                      <button type="button" className="btn btn-sm" onClick={() => tryRelease(c.id)}>
                        <ShieldCheck size={12} /> Attempt release
                      </button>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      <h3 className="cb-section-heading"><Package size={15} /> Batch-Tracked Consumables</h3>
      <div className="table-wrap">
        <table className="cb-table">
          <thead>
            <tr><th>Code</th><th>Material</th><th>Batch #</th><th>Expiry</th><th className="text-right">Remaining</th><th>Alert</th></tr>
          </thead>
          <tbody>
            {data?.batches.map((b) => (
              <tr key={b.id}>
                <td className="mono">{b.code}</td>
                <td>{b.name}</td>
                <td className="mono">{b.batch_number}</td>
                <td className="tabular">{formatDateIN(b.expiry_date)}</td>
                <td className="text-right tabular">{(b.remaining_qty_milli / 1000).toFixed(1)} {b.unit}</td>
                <td>
                  {b.low_stock ? (
                    <span className="badge badge-warn"><AlertTriangle size={11} /> Reorder</span>
                  ) : (
                    <span className="badge badge-ok"><CheckCircle2 size={11} /> OK</span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
