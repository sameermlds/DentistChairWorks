import { useCallback, useEffect, useState } from 'react';
import { Lock, Unlock } from 'lucide-react';
import { apiRequest, setCsrfToken } from './api/client';
import { Layout } from './components/Layout';
import { ToastProvider, useToast } from './components/Toast';
import { TraceModal } from './components/TraceModal';
import { AdminPage } from './pages/AdminPage';
import { BillingPage } from './pages/BillingPage';
import { ChairsidePage } from './pages/ChairsidePage';
import { ConsumablesPage } from './pages/ConsumablesPage';
import { FeedbackPage } from './pages/FeedbackPage';
import { LabPage } from './pages/LabPage';
import { LoginPage } from './pages/LoginPage';
import { ModulesPage } from './pages/ModulesPage';
import { PatientsPage } from './pages/PatientsPage';
import { RecallPage } from './pages/RecallPage';
import { ReportsPage } from './pages/ReportsPage';
import { SchedulePage } from './pages/SchedulePage';
import { SetupPage } from './pages/SetupPage';
import { WaitingDisplayPage } from './pages/WaitingDisplayPage';
import type { MeResponse, NavKey } from './types';

const TITLES: Record<NavKey, string> = {
  schedule: 'Chair Schedule',
  patients: 'Patients & Enquiries',
  chairside: 'Chairside Workspace',
  billing: 'Billing & Receipts',
  reports: 'Reports & Traceability',
  waiting: 'Waiting Room Display',
  lab: 'Dental Laboratory',
  recalls: 'Recalls & Lead Management',
  consumables: 'Consumables & Sterilization',
  feedback: 'Patient Feedback',
  setup: 'Clinic Setup & Masters',
  modules: 'Modules, Bundles & Licensing',
  admin: 'Audit, Backup & Sync',
};

function ChairbookApp() {
  const { notify } = useToast();
  const [me, setMe] = useState<MeResponse | null>(null);
  const [checking, setChecking] = useState(true);
  const [nav, setNav] = useState<NavKey>('schedule');
  const [chairPatientId, setChairPatientId] = useState<string | undefined>();
  const [chairApptId, setChairApptId] = useState<string | undefined>();
  const [trace, setTrace] = useState<{ type: string; id: string } | null>(null);
  const [unlockPw, setUnlockPw] = useState('');

  const loadMe = useCallback(async () => {
    try {
      const res = await apiRequest<MeResponse>('/auth/me');
      setCsrfToken(res.csrf_token);
      setMe(res);
      if (res.user.role === 'dentist' && nav === 'schedule') {
        // Keep schedule accessible, allow seamless jump
      } else if (res.user.role === 'vendor') {
        setNav('modules');
      } else if (res.user.role === 'auditor') {
        setNav('admin');
      }
    } catch {
      setMe(null);
    } finally {
      setChecking(false);
    }
  }, [nav]);

  useEffect(() => {
    loadMe();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (checking) {
    return <div style={{ padding: 40, color: 'var(--ink-muted)' }}>Starting Chairbook…</div>;
  }

  if (!me) {
    return <LoginPage onSuccess={loadMe} />;
  }

  if (me.is_locked) {
    return (
      <div className="login-page">
        <form
          className="login-shell"
          onSubmit={async (e) => {
            e.preventDefault();
            try {
              await apiRequest('/auth/unlock', { method: 'POST', body: JSON.stringify({ password: unlockPw }) });
              setUnlockPw('');
              loadMe();
            } catch {
              notify('Incorrect password.', 'error');
            }
          }}
        >
          <h2 className="cb-icon-title" style={{ marginTop: 0, gap: 8 }}>
            <span className="cb-page-title-icon"><Lock size={15} /></span>
            <span>Workstation Locked</span>
          </h2>
          <p className="text-muted">Signed in as {me.user.full_name}. Enter your password to resume.</p>
          <div className="field">
            <label htmlFor="unlock-pw">Password</label>
            <input id="unlock-pw" type="password" className="input" value={unlockPw} onChange={(e) => setUnlockPw(e.target.value)} required autoFocus />
          </div>
          <button type="submit" className="btn btn-primary" style={{ width: '100%' }}>
            <Unlock size={15} /> Unlock workstation
          </button>
        </form>
      </div>
    );
  }

  return (
    <Layout
      me={me}
      activeNav={nav}
      pageTitle={TITLES[nav]}
      onNavigate={setNav}
      onSwitchBranch={async (branchId) => {
        await apiRequest('/auth/switch-branch', { method: 'POST', body: JSON.stringify({ branch_id: branchId }) });
        await loadMe();
        notify('Switched active branch.');
      }}
      onPresenterBundle={async (bundle) => {
        await apiRequest('/modules/presenter-switch', { method: 'POST', body: JSON.stringify({ module_keys: bundle }) });
        await loadMe();
        notify(bundle ? `Presenter preview: ${bundle.join(', ')}` : 'Reset to licensed All Modules Demo.');
        if (bundle && !bundle.includes('laboratory') && nav === 'lab') setNav('schedule');
        if (bundle && !bundle.includes('recall_crm') && nav === 'recalls') setNav('schedule');
        if (bundle && !bundle.includes('consumables_sterilization') && nav === 'consumables') setNav('schedule');
      }}
      onLock={async () => {
        await apiRequest('/auth/lock', { method: 'POST' });
        loadMe();
      }}
      onLogout={async () => {
        await apiRequest('/auth/logout', { method: 'POST' });
        setMe(null);
      }}
    >
      {nav === 'schedule' && (
        <SchedulePage
          me={me}
          onOpenChairside={(pid, aid) => {
            setChairPatientId(pid);
            setChairApptId(aid);
            setNav('chairside');
          }}
          onOpenWaitingDisplay={() => setNav('waiting')}
        />
      )}
      {nav === 'patients' && (
        <PatientsPage
          me={me}
          onOpenChairside={(pid) => {
            setChairPatientId(pid);
            setNav('chairside');
          }}
        />
      )}
      {nav === 'chairside' && (
        <ChairsidePage
          me={me}
          initialPatientId={chairPatientId}
          appointmentId={chairApptId}
          onTrace={(type, id) => setTrace({ type, id })}
        />
      )}
      {nav === 'billing' && (
        <BillingPage me={me} onTrace={(type, id) => setTrace({ type, id })} />
      )}
      {nav === 'reports' && (
        <ReportsPage me={me} onTrace={(type, id) => setTrace({ type, id })} />
      )}
      {nav === 'waiting' && <WaitingDisplayPage onBack={() => setNav('schedule')} />}
      {nav === 'lab' && <LabPage onTrace={(type, id) => setTrace({ type, id })} />}
      {nav === 'recalls' && <RecallPage />}
      {nav === 'consumables' && <ConsumablesPage />}
      {nav === 'feedback' && <FeedbackPage />}
      {nav === 'setup' && <SetupPage me={me} />}
      {nav === 'modules' && <ModulesPage me={me} onReloadMe={loadMe} />}
      {nav === 'admin' && <AdminPage />}

      {trace && (
        <TraceModal entityType={trace.type} entityId={trace.id} onClose={() => setTrace(null)} />
      )}
    </Layout>
  );
}

export default function App() {
  return (
    <ToastProvider>
      <ChairbookApp />
    </ToastProvider>
  );
}
