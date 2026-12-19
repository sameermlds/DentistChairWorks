import { useState } from 'react';
import {
  Calendar,
  Users,
  Stethoscope,
  ReceiptIndianRupee,
  BarChart3,
  FlaskConical,
  BellRing,
  Package,
  Settings,
  Layers,
  ShieldCheck,
  Lock,
  LogOut,
  Menu,
  X,
  MessageSquare,
  Tv,
  Building2,
  Presentation,
  UserRound,
  Palette,
  Check,
} from 'lucide-react';
import type { MeResponse, NavKey } from '../types';
import { formatRoleLabel } from '../utils/format';
import { THEMES, applyTheme, getSavedTheme, type ThemeId } from '../utils/theme';
import { DentalChairMiniIcon } from './DentalChairIcon';

interface NavDef {
  key: NavKey;
  label: string;
  section: 'core' | 'addons' | 'admin';
  icon: React.ReactNode;
  moduleKey?: string;
  visible: (me: MeResponse) => boolean;
}

const NAV_ITEMS: NavDef[] = [
  {
    key: 'schedule',
    label: 'Chair Schedule',
    section: 'core',
    icon: <Calendar size={16} />,
    visible: () => true,
  },
  {
    key: 'patients',
    label: 'Patients & Enquiries',
    section: 'core',
    icon: <Users size={16} />,
    visible: () => true,
  },
  {
    key: 'chairside',
    label: 'Chairside Chart',
    section: 'core',
    icon: <Stethoscope size={16} />,
    visible: (me) => me.user.has_clinical_read,
  },
  {
    key: 'billing',
    label: 'Billing & Receipts',
    section: 'core',
    icon: <ReceiptIndianRupee size={16} />,
    visible: (me) => !['vendor'].includes(me.user.role),
  },
  {
    key: 'reports',
    label: 'Reports & Trace',
    section: 'core',
    icon: <BarChart3 size={16} />,
    visible: () => true,
  },
  {
    key: 'waiting',
    label: 'Waiting Display',
    section: 'core',
    icon: <Tv size={16} />,
    visible: (me) => ['receptionist', 'clinic_owner', 'assistant', 'dentist'].includes(me.user.role),
  },
  {
    key: 'lab',
    label: 'Dental Lab',
    section: 'addons',
    icon: <FlaskConical size={16} />,
    moduleKey: 'laboratory',
    visible: () => true,
  },
  {
    key: 'recalls',
    label: 'Recalls & Leads',
    section: 'addons',
    icon: <BellRing size={16} />,
    moduleKey: 'recall_crm',
    visible: () => true,
  },
  {
    key: 'consumables',
    label: 'Stock & Sterilization',
    section: 'addons',
    icon: <Package size={16} />,
    moduleKey: 'consumables_sterilization',
    visible: () => true,
  },
  {
    key: 'feedback',
    label: 'Patient Feedback',
    section: 'addons',
    icon: <MessageSquare size={16} />,
    moduleKey: 'patient_feedback',
    visible: () => true,
  },
  {
    key: 'setup',
    label: 'Clinic Setup',
    section: 'admin',
    icon: <Settings size={16} />,
    visible: (me) => me.user.has_setup_write || me.user.role === 'dentist',
  },
  {
    key: 'modules',
    label: 'Modules & CRs',
    section: 'admin',
    icon: <Layers size={16} />,
    visible: (me) => me.user.has_buyer_access || me.user.has_vendor_access || me.presenter_switch_allowed,
  },
  {
    key: 'admin',
    label: 'Audit & Backup',
    section: 'admin',
    icon: <ShieldCheck size={16} />,
    visible: (me) => me.user.has_audit_read || me.user.role === 'clinic_owner',
  },
];

export function Layout({
  me,
  activeNav,
  pageTitle,
  onNavigate,
  onSwitchBranch,
  onPresenterBundle,
  onLock,
  onLogout,
  children,
}: {
  me: MeResponse;
  activeNav: NavKey;
  pageTitle: string;
  onNavigate: (key: NavKey) => void;
  onSwitchBranch: (branchId: string) => void;
  onPresenterBundle: (bundle: string[] | null) => void;
  onLock: () => void;
  onLogout: () => void;
  children: React.ReactNode;
}) {
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [theme, setTheme] = useState<ThemeId>(() => getSavedTheme());

  const handleTheme = (next: ThemeId) => {
    setTheme(next);
    applyTheme(next);
  };

  const activeThemeDef = THEMES.find((t) => t.id === theme) ?? THEMES[0];

  const activeItem = NAV_ITEMS.find((i) => i.key === activeNav);

  const visibleItems = NAV_ITEMS.filter((item) => {
    if (!item.visible(me)) return false;
    if (item.moduleKey && !me.enabled_modules.includes(item.moduleKey)) return false;
    return true;
  });

  const renderSection = (sec: 'core' | 'addons' | 'admin', title: string) => {
    const list = visibleItems.filter((i) => i.section === sec);
    if (list.length === 0) return null;
    return (
      <>
        <div className="cb-nav-section">{title}</div>
        {list.map((item) => (
          <button
            key={item.key}
            type="button"
            className={`cb-nav-btn ${activeNav === item.key ? 'active' : ''}`}
            onClick={() => {
              onNavigate(item.key);
              setDrawerOpen(false);
            }}
          >
            {item.icon}
            <span>{item.label}</span>
          </button>
        ))}
      </>
    );
  };

  return (
    <div className="cb-app">
      <aside className={`cb-sidebar no-print ${drawerOpen ? 'open' : ''}`} aria-label="Main navigation">
        <div className="cb-brand">
          <div className="cb-brand-mark" title={`Chairbook · ${me.clinic.clinic_name}`}>
            {me.clinic.logo_text || <DentalChairMiniIcon size={17} />}
          </div>
          <div style={{ minWidth: 0, flex: 1 }}>
            <div className="cb-brand-name" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
              <span>Chairbook</span>
              <DentalChairMiniIcon size={14} />
            </div>
            <div className="cb-brand-sub" title={me.clinic.clinic_name}>
              {me.clinic.clinic_name}
            </div>
          </div>
          <button
            type="button"
            className="btn btn-sm cb-menu-toggle"
            onClick={() => setDrawerOpen(false)}
            aria-label="Close menu"
          >
            <X size={14} />
          </button>
        </div>

        <nav className="cb-nav">
          {renderSection('core', 'Clinic')}
          {renderSection('addons', 'Modules')}
          {renderSection('admin', 'Control')}
        </nav>

        <div className="cb-theme-box" aria-label="Appearance theme">
          <div className="cb-theme-head">
            <span className="cb-meta-item" style={{ gap: 4 }}>
              <Palette size={12} /> Theme
            </span>
            <span style={{ fontWeight: 500, textTransform: 'none', letterSpacing: 0, color: 'var(--ink-secondary)' }}>
              {activeThemeDef.label}
            </span>
          </div>
          <div className="cb-theme-swatches" role="radiogroup" aria-label="Select color theme">
            {THEMES.map((t) => {
              const active = t.id === theme;
              return (
                <button
                  key={t.id}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  aria-label={`${t.label} theme — ${t.description}`}
                  title={`${t.label}: ${t.description}`}
                  className={`cb-theme-swatch ${active ? 'active' : ''}`}
                  style={{ background: t.swatchBg }}
                  onClick={() => handleTheme(t.id)}
                >
                  <span
                    className="cb-theme-swatch-split"
                    style={{
                      background: `linear-gradient(135deg, ${t.swatchBg} 52%, ${t.swatchAccent} 52%)`,
                    }}
                  />
                  {active && (
                    <Check
                      size={11}
                      strokeWidth={3}
                      style={{
                        position: 'relative',
                        zIndex: 1,
                        color: t.id === 'night' ? '#ffffff' : '#1c1c1a',
                        filter: t.id === 'night' ? 'drop-shadow(0 0 1px rgba(0,0,0,0.8))' : 'drop-shadow(0 0 1px rgba(255,255,255,0.9))',
                      }}
                    />
                  )}
                </button>
              );
            })}
          </div>
        </div>

        <div className="cb-sidebar-footer">
          <div style={{ display: 'flex', alignItems: 'center', gap: 7, marginBottom: 2 }}>
            <UserRound size={14} style={{ color: 'var(--accent-indigo)', flexShrink: 0 }} />
            <div style={{ minWidth: 0 }}>
              <div style={{ fontWeight: 600, color: 'var(--ink-primary)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {me.user.full_name}
              </div>
              <div style={{ fontSize: 11.5 }}>{formatRoleLabel(me.user.role)}</div>
            </div>
          </div>
          <div style={{ display: 'flex', gap: 6, marginTop: 8 }}>
            <button type="button" className="btn btn-sm" onClick={onLock} title="Lock workstation">
              <Lock size={13} /> Lock
            </button>
            <button type="button" className="btn btn-sm" onClick={onLogout} title="Sign out">
              <LogOut size={13} /> Sign out
            </button>
          </div>
        </div>
      </aside>

      <div className="cb-main">
        {me.presenter_switch_allowed && (
          <div className="cb-demo-banner no-print">
            <span className="cb-callout-row">
              <Presentation size={14} />
              <span>
                <strong>SALES DEMO</strong> · Fictional Thane practice ·{' '}
                {me.entitlement_source === 'presenter_preview'
                  ? 'Previewing custom bundle'
                  : 'Licensed All Modules Demo'}
              </span>
            </span>
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
              <span style={{ fontWeight: 600 }}>Presenter preview:</span>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => onPresenterBundle(['core'])}
              >
                Core only
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => onPresenterBundle(['core', 'laboratory', 'recall_crm', 'practice_analytics'])}
              >
                Growth
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => onPresenterBundle(null)}
              >
                All Modules
              </button>
            </div>
          </div>
        )}

        <header className="cb-topbar no-print">
          <div className="cb-topbar-left">
            <button
              type="button"
              className="btn btn-sm cb-menu-toggle"
              onClick={() => setDrawerOpen(true)}
              aria-label="Open menu"
            >
              <Menu size={16} />
            </button>
            <h1 className="cb-page-title">
              {activeItem && <span className="cb-page-title-icon" aria-hidden="true">{activeItem.icon}</span>}
              <span>{pageTitle}</span>
            </h1>
          </div>

          <div className="cb-topbar-right">
            {me.branches.length > 1 ? (
              <label style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12.5 }}>
                <Building2 size={14} style={{ color: 'var(--ink-muted)' }} />
                <span className="text-muted">Branch:</span>
                <select
                  className="select"
                  style={{ width: 'auto', minHeight: 32, padding: '4px 8px' }}
                  value={me.user.active_branch_id}
                  onChange={(e) => onSwitchBranch(e.target.value)}
                  aria-label="Active branch"
                >
                  {me.branches.map((b) => (
                    <option key={b.id} value={b.id}>
                      {b.name}
                    </option>
                  ))}
                </select>
              </label>
            ) : (
              <span className="badge badge-neutral">
                <Building2 size={12} />
                {me.branches[0]?.name || 'Main Clinic'}
              </span>
            )}
          </div>
        </header>

        <main className="cb-content">{children}</main>
      </div>
    </div>
  );
}
