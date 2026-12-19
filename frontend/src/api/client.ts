import type { ApiErrorDetail } from '../types';

let csrfToken = '';

export function setCsrfToken(token: string) {
  csrfToken = token;
}

export function makeIdempotencyKey(prefix = 'op'): string {
  const rand = typeof crypto !== 'undefined' && crypto.randomUUID
    ? crypto.randomUUID()
    : `${Date.now()}-${Math.random().toString(36).slice(2)}`;
  return `${prefix}-${rand}`;
}

export class ApiClientError extends Error {
  detail: ApiErrorDetail;
  status: number;

  constructor(status: number, detail: ApiErrorDetail) {
    super(detail.message);
    this.status = status;
    this.detail = detail;
  }
}

export async function apiRequest<T>(
  path: string,
  options: RequestInit & { idempotencyKey?: string } = {},
): Promise<T> {
  const headers = new Headers(options.headers || {});
  if (!(options.body instanceof FormData) && !headers.has('Content-Type') && options.body) {
    headers.set('Content-Type', 'application/json');
  }
  const method = (options.method || 'GET').toUpperCase();
  if (method !== 'GET' && method !== 'HEAD' && csrfToken) {
    headers.set('X-CSRF-Token', csrfToken);
  }
  if (options.idempotencyKey) {
    headers.set('Idempotency-Key', options.idempotencyKey);
  }

  const resp = await fetch(`/api/v1${path}`, {
    ...options,
    headers,
    credentials: 'include',
  });

  if (!resp.ok) {
    let detail: ApiErrorDetail = {
      code: 'INTERNAL_ERROR',
      message: `Request failed (${resp.status}).`,
      context: {},
      suggested_fix: 'Retry in a moment.',
      retryable: true,
      help_role: 'clinic_owner',
      support_ref: 'CB-CLIENT',
    };
    try {
      const parsed = await resp.json();
      if (parsed && parsed.error) {
        detail = parsed.error as ApiErrorDetail;
      }
    } catch {
      // keep fallback detail
    }
    throw new ApiClientError(resp.status, detail);
  }

  const ct = resp.headers.get('content-type') || '';
  if (ct.includes('application/json')) {
    return (await resp.json()) as T;
  }
  return (await resp.text()) as unknown as T;
}
