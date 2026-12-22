import './align.css';

export type AxisAlign = 'start' | 'center' | 'end';

export interface AlignGridProps {
  dir: 'row' | 'col';
  h: AxisAlign | null;
  v: AxisAlign | null;
  between?: boolean;
  onChange: (h: AxisAlign, v: AxisAlign) => void;
}

const AX: AxisAlign[] = ['start', 'center', 'end'];

export function AlignGrid({ dir, h, v, between, onChange }: AlignGridProps) {
  return (
    <div class={`up-align dir-${dir} ${between ? 'is-between' : ''}`} role="radiogroup" aria-label="Alignment">
      {AX.map((vv) =>
        AX.map((hh) => {
          const on = h === hh && v === vv;
          const lineOn = between && (dir === 'row' ? v === vv : h === hh);
          return (
            <button
              type="button"
              role="radio"
              aria-checked={on}
              aria-label={`Align ${vv} ${hh}`}
              class={`up-align-cell ${on ? 'is-on' : ''} ${lineOn ? 'is-line' : ''}`}
              data-h={hh}
              data-v={vv}
              onClick={() => onChange(hh, vv)}
            >
              <span class="up-align-dot" />
              <span class={`up-align-bars a-${dir === 'row' ? vv : hh}`}>
                <i />
                <i />
                <i />
              </span>
            </button>
          );
        }),
      )}
    </div>
  );
}
