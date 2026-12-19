import { useState } from 'react';
import { Lock, LogIn, UserRound, Users } from 'lucide-react';
import { apiRequest, ApiClientError } from '../api/client';
import { DentalChairMiniIcon } from '../components/DentalChairIcon';

const DEMO_ROLES = [
  { user: 'reception', label: 'Reception (Priya Jadhav)' },
  { user: 'dentist', label: 'Dentist (Dr. Meera Deshmukh)' },
  { user: 'dentist2', label: 'Dentist 2 (Dr. Rohan — Naupada only)' },
  { user: 'billing', label: 'Billing Desk (Nitin Bhosale)' },
  { user: 'assistant', label: 'Assistant (Sneha Sawant)' },
  { user: 'owner', label: 'Clinic Owner (Full access)' },
  { user: 'admin', label: 'Admin Only (No clinical access)' },
  { user: 'auditor', label: 'Auditor (Read-only)' },
  { user: 'buyer', label: 'Buyer (Modules & CRs)' },
  { user: 'vendor', label: 'Vendor Demo (License signing)' },
];

export function LoginPage({ onSuccess }: { onSuccess: () => void }) {
  const [username, setUsername] = useState('reception');
  const [password, setPassword] = useState('Chairbook@2026');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await apiRequest('/auth/login', {
        method: 'POST',
        body: JSON.stringify({ username, password, channel: 'web', device_label: 'chairbook-web' }),
      });
      onSuccess();
    } catch (err: unknown) {
      if (err instanceof ApiClientError) {
        setError(`${err.detail.message} (${err.detail.code})`);
      } else {
        setError('Unable to reach Chairbook server.');
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="login-page">
      <div className="login-shell">
        <div style={{ display: 'flex', alignItems: 'center', gap: 12, marginBottom: 18 }}>
          <div className="cb-login-badge" title="Chairbook Dental Suite">
            <DentalChairMiniIcon size={21} />
          </div>
          <div>
            <h1 style={{ margin: 0, fontSize: 19 }}>Chairbook</h1>
            <div className="text-muted" style={{ fontSize: 12.5 }}>
              Dental Clinic CRM &amp; Mini EMR · Local SQLite Edition
            </div>
          </div>
        </div>

        <form onSubmit={handleSubmit}>
          {error && <div className="callout callout-danger">{error}</div>}
          <div className="field">
            <label htmlFor="login-username">Username</label>
            <div className="cb-input-icon-wrap">
              <UserRound size={15} />
              <input
                id="login-username"
                className="input"
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                autoComplete="username"
                required
              />
            </div>
          </div>
          <div className="field">
            <label htmlFor="login-password">Password</label>
            <div className="cb-input-icon-wrap">
              <Lock size={15} />
              <input
                id="login-password"
                type="password"
                className="input"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                autoComplete="current-password"
                required
              />
            </div>
          </div>
          <button type="submit" className="btn btn-primary" style={{ width: '100%' }} disabled={busy}>
            <LogIn size={15} />
            {busy ? 'Signing in…' : 'Sign in to Chairbook'}
          </button>
        </form>

        <div style={{ marginTop: 18, paddingTop: 14, borderTop: '1px solid var(--rule-hairline)' }}>
          <div className="cb-meta-item" style={{ fontSize: 11.5, fontWeight: 600, color: 'var(--ink-muted)', marginBottom: 8, textTransform: 'uppercase', letterSpacing: '0.05em', gap: 5 }}>
            <Users size={12} /> Local Demo Accounts (Password: Chairbook@2026)
          </div>
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 5 }}>
            {DEMO_ROLES.map((r) => (
              <button
                key={r.user}
                type="button"
                className={`btn btn-sm ${username === r.user ? 'btn-primary' : ''}`}
                onClick={() => {
                  setUsername(r.user);
                  setPassword('Chairbook@2026');
                }}
              >
                {r.user}
              </button>
            ))}
          </div>
          <div className="text-muted" style={{ fontSize: 11.5, marginTop: 10 }}>
            All records in this demo are fictional synthetic examples for Thane Smiles Dental Care.
          </div>
        </div>
      </div>
    </div>
  );
}
