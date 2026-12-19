/**
 * Real scalable vector SVG FDI Two-Digit Odontogram (ISO 3950).
 * Distinct anatomical silhouettes for incisors, canines, premolars, and molars.
 * Supports permanent (11–48), primary (51–85), and mixed dentition toggle.
 * Labelled Patient Right / Patient Left and Upper / Lower arches.
 * Includes an accessible textual chart table alternative.
 */

import { useMemo, useState } from 'react';
import { FileText, LayoutGrid, Table2 } from 'lucide-react';
import type { ToothFinding } from '../types';
import { ToothMiniIcon } from './DentalChairIcon';

const UPPER_PERM_R = ['18', '17', '16', '15', '14', '13', '12', '11'];
const UPPER_PERM_L = ['21', '22', '23', '24', '25', '26', '27', '28'];
const LOWER_PERM_R = ['48', '47', '46', '45', '44', '43', '42', '41'];
const LOWER_PERM_L = ['31', '32', '33', '34', '35', '36', '37', '38'];

const UPPER_PRIM_R = ['55', '54', '53', '52', '51'];
const UPPER_PRIM_L = ['61', '62', '63', '64', '65'];
const LOWER_PRIM_R = ['85', '84', '83', '82', '81'];
const LOWER_PRIM_L = ['71', '72', '73', '74', '75'];

export type ToothCategory = ToothFinding['category'];

const CATEGORY_STYLE: Record<ToothCategory, { fill: string; stroke: string; symbol: string; label: string }> = {
  finding: { fill: '#f9e8e7', stroke: '#9a2f2a', symbol: '!', label: 'Finding' },
  proposed: { fill: '#faf0de', stroke: '#8c5a12', symbol: '◇', label: 'Proposed' },
  completed: { fill: '#e7f2ec', stroke: '#2c6648', symbol: '✓', label: 'Completed' },
  existing: { fill: '#e7f0f7', stroke: '#2d5575', symbol: '●', label: 'Existing' },
  watch: { fill: '#ebe7de', stroke: '#5a574f', symbol: '?', label: 'Watch' },
  missing: { fill: '#e4dfd6', stroke: '#8d877c', symbol: '✕', label: 'Missing' },
};

function toothKind(fdi: string): 'molar' | 'premolar' | 'canine' | 'incisor' {
  const pos = fdi[1];
  const isPrim = ['5', '6', '7', '8'].includes(fdi[0]);
  if (isPrim) {
    if (pos === '4' || pos === '5') return 'molar';
    if (pos === '3') return 'canine';
    return 'incisor';
  }
  if (pos === '6' || pos === '7' || pos === '8') return 'molar';
  if (pos === '4' || pos === '5') return 'premolar';
  if (pos === '3') return 'canine';
  return 'incisor';
}

function ToothGlyph({
  fdi,
  isUpper,
  isPrimary,
  selected,
  category,
  findingCount,
  onSelect,
}: {
  fdi: string;
  isUpper: boolean;
  isPrimary: boolean;
  selected: boolean;
  category: ToothCategory | null;
  findingCount: number;
  onSelect: (fdi: string) => void;
}) {
  const kind = toothKind(fdi);
  const st = category ? CATEGORY_STYLE[category] : null;
  const fill = selected ? '#eaeff7' : st ? st.fill : '#fdfbf7';
  const stroke = selected ? '#3f4e7a' : st ? st.stroke : '#7c766a';
  const sw = selected ? 2.1 : 1.25;
  const isMissing = category === 'missing';
  const scale = isPrimary ? 0.84 : 1;

  // Anatomical root + crown vector paths (distinct per tooth class!)
  const crownPath =
    kind === 'molar'
      ? isUpper
        ? 'M6,28 C5,20 9,15 16,17 C23,15 27,20 26,28 C27,36 24,42 18,41 C16,40 14,41 12,41 C8,42 5,36 6,28 Z'
        : 'M6,18 C5,10 9,5 16,7 C23,5 27,10 26,18 C27,26 24,31 18,30 C16,29 14,30 12,30 C8,31 5,26 6,18 Z'
      : kind === 'premolar'
        ? isUpper
          ? 'M9,28 C8,21 11,16 16,16 C21,16 24,21 23,28 C24,35 21,41 16,41 C11,41 8,35 9,28 Z'
          : 'M9,18 C8,11 11,6 16,6 C21,6 24,11 23,18 C24,25 21,30 16,30 C11,30 8,25 9,18 Z'
        : kind === 'canine'
          ? isUpper
            ? 'M10,27 C10,20 12,15 16,14 C20,15 22,20 22,27 C22,34 19,40 16,43 C13,40 10,34 10,27 Z'
            : 'M10,20 C10,13 13,7 16,4 C19,7 22,13 22,20 C22,26 20,31 16,32 C12,31 10,26 10,20 Z'
          : // incisor
            isUpper
              ? 'M10,27 C10,21 12,17 16,17 C20,17 22,21 22,27 L21,41 C19,42 13,42 11,41 Z'
              : 'M11,6 C13,5 19,5 21,6 L22,20 C22,26 20,30 16,30 C12,30 10,26 10,20 Z';

  const rootPath =
    kind === 'molar'
      ? isUpper
        ? 'M10,18 L8,5 C8,2 11,2 12,6 L14,16 M18,16 L20,6 C21,2 24,2 24,5 L22,18 M15,17 L16,3 C16,1 18,1 18,3 L17,17'
        : 'M10,29 L9,43 C9,46 12,46 13,42 L15,30 M17,30 L19,42 C20,46 23,46 23,43 L22,29'
      : kind === 'premolar'
        ? isUpper
          ? 'M12,17 L11,5 C11,2 15,2 15,5 L16,16 M16,16 L17,5 C17,2 21,2 21,5 L20,17'
          : 'M13,29 L15,44 C15,46 17,46 17,44 L19,29'
        : // canine / incisor
          isUpper
            ? 'M12,19 L14,3 C14,1 18,1 18,3 L20,19'
            : 'M12,28 L14,44 C14,46 18,46 18,44 L20,28';

  return (
    <button
      type="button"
      onClick={() => onSelect(fdi)}
      aria-label={`Tooth ${fdi}${category ? `, ${CATEGORY_STYLE[category].label}` : ''}${findingCount ? `, ${findingCount} records` : ''}`}
      aria-pressed={selected}
      style={{
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 2,
        padding: '4px 1px',
        minWidth: isPrimary ? 34 : 36,
        minHeight: 68,
        borderRadius: 5,
        border: selected ? '2px solid #3f4e7a' : '1px solid transparent',
        background: selected ? '#eaeff7' : 'transparent',
        cursor: 'pointer',
      }}
    >
      {isUpper && (
        <span className="tabular" style={{ fontSize: 11, fontWeight: selected ? 700 : 600, color: selected ? 'var(--accent-indigo)' : 'var(--ink-secondary)' }}>
          {fdi}
        </span>
      )}
      <svg
        width={32 * scale}
        height={48 * scale}
        viewBox="0 0 32 48"
        aria-hidden="true"
        style={{ opacity: isMissing ? 0.45 : 1 }}
      >
        <path d={rootPath} fill="#ede8de" stroke={stroke} strokeWidth={1.1} strokeLinecap="round" strokeLinejoin="round" />
        <path d={crownPath} fill={fill} stroke={stroke} strokeWidth={sw} strokeLinejoin="round" />
        {/* Occlusal/fissure subtle anatomy line on molars & premolars */}
        {kind === 'molar' && (
          <path
            d={isUpper ? 'M11,29 Q16,26 21,29 M16,23 L16,35' : 'M11,18 Q16,15 21,18 M16,12 L16,24'}
            fill="none"
            stroke={stroke}
            strokeWidth={0.85}
            opacity={0.55}
          />
        )}
        {isMissing && (
          <>
            <line x1="6" y1="10" x2="26" y2="38" stroke="#9a2f2a" strokeWidth={2} />
            <line x1="26" y1="10" x2="6" y2="38" stroke="#9a2f2a" strokeWidth={2} />
          </>
        )}
        {st && !isMissing && (
          <text
            x="16"
            y={isUpper ? '33' : '22'}
            textAnchor="middle"
            fontSize="11"
            fontWeight="700"
            fill={st.stroke}
          >
            {st.symbol}
          </text>
        )}
      </svg>
      {!isUpper && (
        <span className="tabular" style={{ fontSize: 11, fontWeight: selected ? 700 : 600, color: selected ? 'var(--accent-indigo)' : 'var(--ink-secondary)' }}>
          {fdi}
        </span>
      )}
    </button>
  );
}

export function Odontogram({
  findings,
  selectedTooth,
  onSelectTooth,
  selectedSurfaces,
  onToggleSurface,
}: {
  findings: ToothFinding[];
  selectedTooth: string;
  onSelectTooth: (fdi: string) => void;
  selectedSurfaces: string[];
  onToggleSurface: (surface: string) => void;
}) {
  const [dentition, setDentition] = useState<'permanent' | 'mixed' | 'primary'>('permanent');
  const [viewMode, setViewMode] = useState<'chart' | 'table'>('chart');

  const byTooth = useMemo(() => {
    const map = new Map<string, ToothFinding[]>();
    for (const f of findings) {
      const teeth = f.tooth_fdi.split(',').map((t) => t.trim());
      for (const t of teeth) {
        const list = map.get(t) || [];
        list.push(f);
        map.set(t, list);
      }
    }
    return map;
  }, [findings]);

  const primaryStatus = (fdi: string): ToothCategory | null => {
    const list = byTooth.get(fdi);
    if (!list || list.length === 0) return null;
    const priority: ToothCategory[] = ['missing', 'finding', 'proposed', 'completed', 'existing', 'watch'];
    for (const p of priority) {
      if (list.some((x) => x.category === p)) return p;
    }
    return list[0].category;
  };

  const renderArchRow = (right: string[], left: string[], isUpper: boolean, isPrimary: boolean) => (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', gap: 2, overflowX: 'auto', paddingBottom: 2 }}>
      <div style={{ display: 'flex', gap: 1 }}>
        {right.map((fdi) => (
          <ToothGlyph
            key={fdi}
            fdi={fdi}
            isUpper={isUpper}
            isPrimary={isPrimary}
            selected={selectedTooth === fdi}
            category={primaryStatus(fdi)}
            findingCount={(byTooth.get(fdi) || []).length}
            onSelect={onSelectTooth}
          />
        ))}
      </div>
      <div style={{ width: 2, alignSelf: 'stretch', background: '#bdb5a5', margin: '0 6px', flexShrink: 0 }} aria-hidden="true" />
      <div style={{ display: 'flex', gap: 1 }}>
        {left.map((fdi) => (
          <ToothGlyph
            key={fdi}
            fdi={fdi}
            isUpper={isUpper}
            isPrimary={isPrimary}
            selected={selectedTooth === fdi}
            category={primaryStatus(fdi)}
            findingCount={(byTooth.get(fdi) || []).length}
            onSelect={onSelectTooth}
          />
        ))}
      </div>
    </div>
  );

  // Anatomically appropriate surfaces for the selected tooth
  const surfaceOptions = useMemo(() => {
    if (!selectedTooth || selectedTooth === 'NONE' || selectedTooth === 'ALL' || selectedTooth.includes(',')) {
      return ['WHOLE'];
    }
    const pos = selectedTooth[1];
    const isUpper = ['1', '2', '5', '6'].includes(selectedTooth[0]);
    if (['1', '2', '3'].includes(pos)) {
      return isUpper ? ['WHOLE', 'M', 'D', 'La', 'P', 'I'] : ['WHOLE', 'M', 'D', 'La', 'L', 'I'];
    }
    return isUpper ? ['WHOLE', 'M', 'D', 'B', 'P', 'O'] : ['WHOLE', 'M', 'D', 'B', 'L', 'O'];
  }, [selectedTooth]);

  return (
    <div className="panel">
      <div className="panel-header" style={{ flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
          <h3 className="panel-title"><ToothMiniIcon size={15} /> FDI Odontogram</h3>
          <div style={{ display: 'flex', gap: 4 }}>
            {(['permanent', 'mixed', 'primary'] as const).map((mode) => (
              <button
                key={mode}
                type="button"
                className={`btn btn-sm ${dentition === mode ? 'btn-primary' : ''}`}
                onClick={() => setDentition(mode)}
              >
                {mode === 'permanent' ? 'Permanent' : mode === 'mixed' ? 'Mixed' : 'Primary'}
              </button>
            ))}
          </div>
        </div>
        <div style={{ display: 'flex', gap: 4 }}>
          <button
            type="button"
            className={`btn btn-sm ${viewMode === 'chart' ? 'btn-primary' : ''}`}
            onClick={() => setViewMode('chart')}
          >
            <LayoutGrid size={13} /> SVG Chart
          </button>
          <button
            type="button"
            className={`btn btn-sm ${viewMode === 'table' ? 'btn-primary' : ''}`}
            onClick={() => setViewMode('table')}
          >
            <Table2 size={13} /> Textual Chart
          </button>
          <button
            type="button"
            className={`btn btn-sm ${selectedTooth === 'NONE' ? 'btn-primary' : ''}`}
            onClick={() => onSelectTooth('NONE')}
          >
            <FileText size={13} /> No tooth / General
          </button>
        </div>
      </div>

      <div className="panel-body">
        {viewMode === 'chart' ? (
          <>
            <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 11.5, color: 'var(--ink-muted)', fontWeight: 600, marginBottom: 6, textTransform: 'uppercase', letterSpacing: '0.05em' }}>
              <span>Patient Right (Q1 / Q4)</span>
              <span>Upper Arch</span>
              <span>Patient Left (Q2 / Q3)</span>
            </div>

            {(dentition === 'permanent' || dentition === 'mixed') && renderArchRow(UPPER_PERM_R, UPPER_PERM_L, true, false)}
            {(dentition === 'primary' || dentition === 'mixed') && (
              <div style={{ marginTop: 4 }}>{renderArchRow(UPPER_PRIM_R, UPPER_PRIM_L, true, true)}</div>
            )}

            <div style={{ borderTop: '1px solid var(--rule-strong)', margin: '10px 0', position: 'relative' }} />

            {(dentition === 'primary' || dentition === 'mixed') && (
              <div style={{ marginBottom: 4 }}>{renderArchRow(LOWER_PRIM_R, LOWER_PRIM_L, false, true)}</div>
            )}
            {(dentition === 'permanent' || dentition === 'mixed') && renderArchRow(LOWER_PERM_R, LOWER_PERM_L, false, false)}

            <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 11.5, color: 'var(--ink-muted)', fontWeight: 600, marginTop: 6, textTransform: 'uppercase', letterSpacing: '0.05em' }}>
              <span>Patient Right</span>
              <span>Lower Arch</span>
              <span>Patient Left</span>
            </div>

            {/* Surface selector for the active tooth */}
            <div style={{ marginTop: 12, paddingTop: 10, borderTop: '1px solid var(--rule-hairline)', display: 'flex', alignItems: 'center', justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
                <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--ink-secondary)' }}>
                  Selected: <strong className="mono">{selectedTooth || '—'}</strong> · Surfaces:
                </span>
                {surfaceOptions.map((surf) => {
                  const active = selectedSurfaces.includes(surf);
                  return (
                    <button
                      key={surf}
                      type="button"
                      className={`btn btn-sm ${active ? 'btn-primary' : ''}`}
                      onClick={() => onToggleSurface(surf)}
                      aria-pressed={active}
                    >
                      {surf}
                    </button>
                  );
                })}
              </div>
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', fontSize: 11.5 }}>
                {(Object.entries(CATEGORY_STYLE) as [ToothCategory, typeof CATEGORY_STYLE.finding][]).map(([k, v]) => (
                  <span key={k} style={{ display: 'inline-flex', alignItems: 'center', gap: 3 }}>
                    <span style={{ display: 'inline-grid', placeItems: 'center', width: 16, height: 16, borderRadius: 3, background: v.fill, border: `1px solid ${v.stroke}`, color: v.stroke, fontWeight: 700, fontSize: 10 }}>
                      {v.symbol}
                    </span>
                    {v.label}
                  </span>
                ))}
              </div>
            </div>
          </>
        ) : (
          <div className="table-wrap">
            <table className="cb-table">
              <thead>
                <tr>
                  <th>Tooth (FDI)</th>
                  <th>Surfaces</th>
                  <th>Category</th>
                  <th>Finding / Work</th>
                  <th>Date</th>
                </tr>
              </thead>
              <tbody>
                {findings.map((f) => {
                  const cs = CATEGORY_STYLE[f.category];
                  return (
                    <tr key={f.id} onClick={() => onSelectTooth(f.tooth_fdi.split(',')[0])} style={{ cursor: 'pointer' }}>
                      <td className="mono" style={{ fontWeight: 600 }}>{f.tooth_fdi}</td>
                      <td className="mono">{f.surfaces}</td>
                      <td>
                        <span className="badge" style={{ background: cs.fill, color: cs.stroke, borderColor: cs.stroke }}>
                          {cs.symbol} {cs.label}
                        </span>
                      </td>
                      <td>{f.condition_label}</td>
                      <td className="tabular">{f.recorded_date}</td>
                    </tr>
                  );
                })}
                {findings.length === 0 && (
                  <tr><td colSpan={5} className="text-muted">No findings recorded on chart yet.</td></tr>
                )}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}
