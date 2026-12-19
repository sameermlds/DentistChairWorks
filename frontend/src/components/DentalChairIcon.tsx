/**
 * Dental operatory chair SVG diagram & compact matching inline icons.
 * Styled to match Chairbook's calm linen, charcoal ink, and muted indigo palette.
 */

export type ChairVariant = 'rvg' | 'endo' | 'hygiene' | 'ortho' | 'default';

export interface ChairAccent {
  variant: ChairVariant;
  bg: string;
  border: string;
  stroke: string;
  cushion: string;
  cushionHighlight: string;
  pillBg: string;
  pillColor: string;
  pillBorder: string;
  tag: string;
}

export function getChairAccent(name: string, description = '', code = ''): ChairAccent {
  const hay = `${code} ${name} ${description}`.toLowerCase();
  if (hay.includes('rvg') || hay.includes('sensor') || hay.includes('primary') || code === 'CH1') {
    return {
      variant: 'rvg',
      bg: 'var(--chair-rvg-bg)',
      border: 'var(--chair-rvg-border)',
      stroke: 'var(--chair-rvg-stroke)',
      cushion: 'var(--chair-rvg-cushion)',
      cushionHighlight: 'var(--chair-hi)',
      pillBg: 'var(--chair-rvg-bg)',
      pillColor: 'var(--chair-rvg-stroke)',
      pillBorder: 'var(--chair-rvg-border)',
      tag: 'RVG',
    };
  }
  if (hay.includes('endo') || hay.includes('restorative') || code === 'CH2') {
    return {
      variant: 'endo',
      bg: 'var(--chair-endo-bg)',
      border: 'var(--chair-endo-border)',
      stroke: 'var(--chair-endo-stroke)',
      cushion: 'var(--chair-endo-cushion)',
      cushionHighlight: 'var(--chair-hi)',
      pillBg: 'var(--chair-endo-bg)',
      pillColor: 'var(--chair-endo-stroke)',
      pillBorder: 'var(--chair-endo-border)',
      tag: 'Endo',
    };
  }
  if (hay.includes('hygiene') || hay.includes('general') || hay.includes('scaling')) {
    return {
      variant: 'hygiene',
      bg: 'var(--chair-hygiene-bg)',
      border: 'var(--chair-hygiene-border)',
      stroke: 'var(--chair-hygiene-stroke)',
      cushion: 'var(--chair-hygiene-cushion)',
      cushionHighlight: 'var(--chair-hi)',
      pillBg: 'var(--chair-hygiene-bg)',
      pillColor: 'var(--chair-hygiene-stroke)',
      pillBorder: 'var(--chair-hygiene-border)',
      tag: 'Hygiene',
    };
  }
  if (hay.includes('ortho') || hay.includes('consult') || hay.includes('aligner')) {
    return {
      variant: 'ortho',
      bg: 'var(--chair-ortho-bg)',
      border: 'var(--chair-ortho-border)',
      stroke: 'var(--chair-ortho-stroke)',
      cushion: 'var(--chair-ortho-cushion)',
      cushionHighlight: 'var(--chair-hi)',
      pillBg: 'var(--chair-ortho-bg)',
      pillColor: 'var(--chair-ortho-stroke)',
      pillBorder: 'var(--chair-ortho-border)',
      tag: 'Ortho',
    };
  }
  return {
    variant: 'default',
    bg: 'var(--bg-subtle)',
    border: 'var(--rule-strong)',
    stroke: 'var(--ink-secondary)',
    cushion: 'var(--bg-header)',
    cushionHighlight: 'var(--chair-hi)',
    pillBg: 'var(--status-neutral-bg)',
    pillColor: 'var(--ink-secondary)',
    pillBorder: 'var(--rule-strong)',
    tag: '',
  };
}

/**
 * Detailed side-profile diagram of a dental operatory chair with overhead lamp,
 * articulated headrest, hydraulic pedestal, and equipment cue (RVG monitor,
 * endo delivery arm, hygiene scaler, or ortho arch tray).
 */
export function DentalChairDiagram({
  variant = 'default',
  accent,
  size = 56,
  occupied = false,
  className,
}: {
  variant?: ChairVariant;
  accent?: ChairAccent;
  size?: number;
  occupied?: boolean;
  className?: string;
}) {
  const stroke = accent?.stroke ?? '#3f4e7a';
  const cushion = accent?.cushion ?? '#d5dfef';
  const cushionHi = accent?.cushionHighlight ?? '#fdfbf7';
  const resolvedVariant = accent?.variant ?? variant;
  const height = Math.round((size * 46) / 64);

  return (
    <svg
      width={size}
      height={height}
      viewBox="0 0 64 46"
      fill="none"
      className={className}
      aria-hidden="true"
    >
      {/* Subtle floor shadow rule */}
      <line x1="12" y1="42.5" x2="54" y2="42.5" stroke={stroke} strokeOpacity="0.22" strokeWidth="1.2" strokeLinecap="round" />

      {/* Overhead lamp support column (painted behind chair cushion for true depth) */}
      <path
        d="M32 30.5 V14 C32 8.8 29.2 6.8 24.8 6.8 H21.5"
        stroke={stroke}
        strokeWidth="1.9"
        strokeLinecap="round"
        strokeLinejoin="round"
      />

      {/* Articulated arm extending from pole to right-side instrument tray / variant unit */}
      <path
        d="M32 20.5 H43.5"
        stroke={stroke}
        strokeWidth="1.6"
        strokeLinecap="round"
      />

      {/* Subtle overhead operating light rays */}
      <path
        d="M17.2 10.6 L13.8 14.1 M19.5 11.4 L17.3 15.2 M21.4 10.8 L20.4 14.4"
        stroke={stroke}
        strokeOpacity={occupied ? 0.55 : 0.28}
        strokeWidth="1"
        strokeLinecap="round"
        strokeDasharray="1.5 1.5"
      />

      {/* Operating lamp head capsule */}
      <path
        d="M15.8 7.8 C16.3 6.2 18.2 5.4 20.1 6 L22.2 6.8 C22.9 7.1 23.2 7.8 22.9 8.5 L21.9 10.4 C21.5 11 20.8 11.3 20.1 11 L16.2 9.4 C15.6 9.1 15.5 8.4 15.8 7.8 Z"
        fill={occupied ? 'var(--status-warn-bg)' : cushionHi}
        stroke={stroke}
        strokeWidth="1.5"
        strokeLinejoin="round"
      />
      <line x1="16.8" y1="9.2" x2="20.6" y2="10.7" stroke={occupied ? 'var(--status-warn)' : stroke} strokeWidth="1.1" strokeOpacity="0.65" strokeLinecap="round" />

      {/* Floor base plate */}
      <path
        d="M19 42 H41.5 C42.6 42 42.9 40.3 41.6 39.6 L39.2 38.6 H21.2 L18.9 39.6 C17.7 40.3 17.9 42 19 42 Z"
        fill={cushion}
        stroke={stroke}
        strokeWidth="1.6"
        strokeLinejoin="round"
      />

      {/* Hydraulic lift pedestal */}
      <path
        d="M25.5 38.6 L27.3 29.2 H33.8 L35.6 38.6 Z"
        fill={cushionHi}
        stroke={stroke}
        strokeWidth="1.6"
        strokeLinejoin="round"
      />
      <line x1="30.5" y1="30.8" x2="30.5" y2="37.2" stroke={stroke} strokeOpacity="0.28" strokeWidth="1.1" strokeLinecap="round" />

      {/* Headrest mounting stem */}
      <line x1="11.2" y1="15.8" x2="9.1" y2="13.8" stroke={stroke} strokeWidth="1.9" strokeLinecap="round" />

      {/* Ergonomic reclined backrest + seat + leg/footrest */}
      <path
        d="M12.6 15.3 C11.4 14.3 9.7 15.3 10.1 16.8 L12.3 19.6 L20.6 28.4 C21.8 29.6 23.4 30.2 25.1 30.2 H35.6 C36.6 30.2 37.6 30.4 38.5 30.8 L47.2 34.4 C48.7 35 50.2 33.9 49.9 32.3 C49.7 31.4 49.1 30.7 48.2 30.3 L38.4 26.2 C37.2 25.7 35.9 25.5 34.6 25.5 H25.7 C24.6 25.5 23.6 25.1 22.8 24.3 L14.4 16.3 Z"
        fill={cushion}
        stroke={stroke}
        strokeWidth="1.65"
        strokeLinejoin="round"
      />
      {/* Top cushion upholstery highlight */}
      <path
        d="M13.8 16.8 L22.5 25 C23.3 25.8 24.4 26.2 25.5 26.2 H35 C36.1 26.2 37.2 26.4 38.2 26.8 L47.3 30.7"
        stroke={cushionHi}
        strokeWidth="1.4"
        strokeLinecap="round"
        strokeOpacity="0.9"
      />

      {/* Articulated headrest pillow */}
      <path
        d="M4.6 11.4 C4.2 10.1 5.3 8.9 6.6 9.2 L9.7 10.1 C10.8 10.4 11.2 11.7 10.6 12.6 L9.9 13.7 C9.3 14.6 8 14.9 7 14.3 L5.4 13.1 C4.9 12.7 4.7 12 4.6 11.4 Z"
        fill={cushionHi}
        stroke={stroke}
        strokeWidth="1.6"
        strokeLinejoin="round"
      />

      {/* Curved side armrest */}
      <path
        d="M21.5 23.8 H29.5 C30.5 23.8 31.1 24.4 31.2 25.2"
        stroke={stroke}
        strokeWidth="1.7"
        strokeLinecap="round"
      />

      {/* Chair-type equipment cue on right delivery arm */}
      {resolvedVariant === 'rvg' && (
        <g>
          {/* Compact RVG digital sensor monitor mounted on arm */}
          <rect
            x="43.5"
            y="8.2"
            width="15.5"
            height="10.8"
            rx="2"
            fill={cushionHi}
            stroke={stroke}
            strokeWidth="1.5"
          />
          {/* RVG radiograph screen area */}
          <rect x="45.6" y="10.2" width="11.3" height="6.8" rx="1" fill={cushion} stroke={stroke} strokeWidth="0.9" strokeOpacity="0.6" />
          {/* Tiny tooth/sensor waveform inside screen */}
          <path
            d="M47.6 14.2 H49.2 L50.4 11.8 L51.9 15.2 L53.1 13.4 H55"
            stroke={stroke}
            strokeWidth="1.15"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          {/* Monitor stem down to arm */}
          <line x1="51.2" y1="19" x2="51.2" y2="20.6" stroke={stroke} strokeWidth="1.4" />
          <line x1="43.5" y1="20.6" x2="56.5" y2="20.6" stroke={stroke} strokeWidth="1.6" strokeLinecap="round" />
        </g>
      )}

      {resolvedVariant === 'endo' && (
        <g>
          {/* Delivery tray */}
          <rect x="43.5" y="18.2" width="15" height="3.2" rx="1.2" fill={cushionHi} stroke={stroke} strokeWidth="1.4" />
          {/* Twin angled handpiece / endo cords */}
          <path d="M46.8 18.2 L45.8 11.8 C45.7 10.9 46.4 10.1 47.3 10.1 H48.2" stroke={stroke} strokeWidth="1.4" strokeLinecap="round" />
          <path d="M51 18.2 L51.8 10.8 C51.9 9.9 52.6 9.3 53.5 9.3" stroke={stroke} strokeWidth="1.4" strokeLinecap="round" />
          <path d="M54.8 21.4 C54.8 24.4 52.2 24.8 52.2 22.8 V21.4" stroke={stroke} strokeWidth="1.2" strokeLinecap="round" />
          {/* Endo apex/precision head */}
          <circle cx="55.3" cy="11.2" r="2.2" fill={cushion} stroke={stroke} strokeWidth="1.35" />
          <circle cx="55.3" cy="11.2" r="0.7" fill={stroke} />
        </g>
      )}

      {resolvedVariant === 'hygiene' && (
        <g>
          <rect x="43.5" y="18.2" width="14.5" height="3.2" rx="1.2" fill={cushionHi} stroke={stroke} strokeWidth="1.4" />
          {/* Clean water droplet / ultrasonic cue */}
          <path
            d="M50.8 8.2 C50.8 8.2 54.6 12.2 54.6 14.3 C54.6 16.3 52.9 17.5 50.8 17.5 C48.7 17.5 47 16.3 47 14.3 C47 12.2 50.8 8.2 50.8 8.2 Z"
            fill={cushion}
            stroke={stroke}
            strokeWidth="1.35"
            strokeLinejoin="round"
          />
        </g>
      )}

      {resolvedVariant === 'ortho' && (
        <g>
          <rect x="43.5" y="18.2" width="14.5" height="3.2" rx="1.2" fill={cushionHi} stroke={stroke} strokeWidth="1.4" />
          {/* Aligner / arch curve with bracket points */}
          <path d="M45.8 14.2 Q50.8 8.8 55.8 14.2" stroke={stroke} strokeWidth="1.4" strokeLinecap="round" fill="none" />
          <rect x="46.8" y="11.3" width="2" height="2" rx="0.4" fill={cushion} stroke={stroke} strokeWidth="0.9" />
          <rect x="49.8" y="10.4" width="2" height="2" rx="0.4" fill={cushion} stroke={stroke} strokeWidth="0.9" />
          <rect x="52.8" y="11.3" width="2" height="2" rx="0.4" fill={cushion} stroke={stroke} strokeWidth="0.9" />
        </g>
      )}

      {resolvedVariant === 'default' && (
        <g>
          <rect x="43.5" y="18.2" width="14.5" height="3.2" rx="1.2" fill={cushionHi} stroke={stroke} strokeWidth="1.4" />
          <line x1="46.5" y1="15.5" x2="46.5" y2="18.2" stroke={stroke} strokeWidth="1.3" strokeLinecap="round" />
          <line x1="50.5" y1="14.5" x2="50.5" y2="18.2" stroke={stroke} strokeWidth="1.3" strokeLinecap="round" />
        </g>
      )}

      {/* Subtle occupied indicator dot on headrest corner */}
      {occupied && (
        <circle cx="9.2" cy="9.2" r="2.6" fill="var(--accent-indigo)" stroke="var(--chair-hi)" strokeWidth="1.2" />
      )}
    </svg>
  );
}

/**
 * Compact 24×24 dental chair line icon matching Lucide stroke weight.
 */
export function DentalChairMiniIcon({ size = 15, className }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      {/* Overhead dental lamp arm & head */}
      <path d="M13.5 14V5.5a2 2 0 0 0-2-2H9" />
      <path d="M6.5 3.5l2.5 1" />
      {/* Contoured headrest, backrest, seat & leg rest */}
      <path d="M3.5 8.5l2 2" />
      <path d="M5 10l4 5h6.5l4.5 2.2" />
      <path d="M7.5 10.5l2.5 3h5" />
      {/* Hydraulic pedestal & base */}
      <path d="M11.5 15v5.5" />
      <path d="M7.5 20.5h8" />
    </svg>
  );
}

/**
 * Compact 24×24 anatomical tooth line icon matching Lucide stroke weight.
 */
export function ToothMiniIcon({ size = 15, className }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <path d="M7.5 4.2C5.2 4.2 3.8 6.2 4 8.8c.2 2.4 1.3 4.2 2 6.8.5 1.8.8 4.4 2.1 4.4 1.2 0 1.4-2.5 2.2-4.6.3-.8 1.4-.8 1.7 0 .8 2.1 1 4.6 2.2 4.6 1.3 0 1.6-2.6 2.1-4.4.7-2.6 1.8-4.4 2-6.8.2-2.6-1.2-4.6-3.5-4.6-1.3 0-2.1.6-2.8.6s-1.5-.6-2.8-.6z" />
    </svg>
  );
}
