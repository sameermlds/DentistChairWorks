export interface UserInfo {
  id: string;
  username: string;
  full_name: string;
  role: string;
  can_sign_clinical: boolean;
  is_practitioner: boolean;
  registration_number: string;
  registration_council: string;
  active_branch_id: string;
  all_branches_access: boolean;
  has_clinical_read: boolean;
  has_clinical_write: boolean;
  has_signing_rights: boolean;
  has_billing_write: boolean;
  has_setup_write: boolean;
  has_audit_read: boolean;
  has_buyer_access: boolean;
  has_vendor_access: boolean;
}

export interface BranchInfo {
  id: string;
  code: string;
  name: string;
  is_primary: boolean;
}

export interface ClinicInfo {
  installation_id: string;
  clinic_name: string;
  tagline: string;
  logo_text: string;
  mode: 'demo' | 'customer';
  currency: string;
  default_slot_minutes: number;
  idle_lock_minutes: number;
}

export interface MeResponse {
  user: UserInfo;
  csrf_token: string;
  is_locked: boolean;
  enabled_modules: string[];
  entitlement_source: string;
  app_mode: 'demo' | 'customer';
  presenter_switch_allowed: boolean;
  clinic: ClinicInfo;
  branches: BranchInfo[];
}

export interface ApiErrorDetail {
  code: string;
  field?: string | null;
  message: string;
  context: Record<string, unknown>;
  suggested_fix: string;
  retryable: boolean;
  help_role: string;
  support_ref: string;
}

export interface AppointmentItem {
  id: string;
  patient_id: string;
  patient_number: string;
  patient_name: string;
  dentist_id: string;
  dentist_name: string;
  chair_id: string;
  chair_name: string;
  start_time: string;
  end_time: string;
  duration_minutes: number;
  reason: string;
  source: string;
  status: string;
  token_number: string;
  arrived_at?: string | null;
  seated_at?: string | null;
  checked_out_at?: string | null;
  version: number;
  has_alert_flag: boolean;
  overdue_lab_case?: { case_number: string; due_date: string } | null;
}

export interface PatientSummary {
  id: string;
  patient_number: string;
  full_name: string;
  date_of_birth?: string | null;
  sex: string;
  phone: string;
  preferred_language: string;
  guardian_name: string;
  has_medical_alert: boolean;
  status: string;
  primary_branch_id: string;
  marketing_opt_out: boolean;
  legal_hold: boolean;
  contact_consent_sms: boolean;
  version: number;
}

export interface ToothFinding {
  id: string;
  tooth_fdi: string;
  surfaces: string;
  category: 'existing' | 'finding' | 'proposed' | 'completed' | 'watch' | 'missing';
  condition_code: string;
  condition_label: string;
  severity: string;
  notes: string;
  recorded_date: string;
  linked_plan_item_id?: string | null;
  linked_note_id?: string | null;
  recorded_by_name: string;
  created_at: string;
}

export type NavKey =
  | 'schedule'
  | 'patients'
  | 'chairside'
  | 'billing'
  | 'reports'
  | 'lab'
  | 'recalls'
  | 'consumables'
  | 'feedback'
  | 'setup'
  | 'modules'
  | 'admin'
  | 'waiting';
