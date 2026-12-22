import { ICONS, type IconName } from './icons';

export type { IconName };

export const ICON_NAMES: string[] = Object.keys(ICONS);

export interface IconProps {
  name: IconName | string;
  size?: number;
  stroke?: number;
  class?: string;
  style?: string | Record<string, string | number>;
  label?: string;
}

export function Icon({ name, size = 16, stroke, class: cls, style, label }: IconProps) {
  const body = ICONS[name] ?? ICONS['square-dashed'];
  const filled = body.startsWith('F');
  const html = filled ? `<path d="${body.slice(1)}"/>` : body;
  return (
    <svg
      class={cls ? `up-icon ${cls}` : 'up-icon'}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={filled ? 'currentColor' : 'none'}
      stroke={filled ? 'none' : 'currentColor'}
      stroke-width={stroke ?? 'var(--icon-stroke)'}
      stroke-linecap="round"
      stroke-linejoin="round"
      style={style}
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : 'true'}
      dangerouslySetInnerHTML={{ __html: html }}
    />
  );
}

export function Mark({ size = 20 }: { size?: number }) {
  return (
    <svg class="up-mark" width={size} height={size} viewBox="0 0 20 20" aria-label="Underpaint" role="img">
      <defs>
        <linearGradient id="up-mark-g" x1="0" y1="1" x2="1" y2="0">
          <stop offset="0" stop-color="var(--brand-a)" />
          <stop offset="1" stop-color="var(--brand-b)" />
        </linearGradient>
      </defs>
      <rect x="1" y="6" width="13" height="13" rx="3.5" fill="url(#up-mark-g)" />
      <rect x="6" y="1" width="13" height="13" rx="3.5" fill="var(--ink)" />
      <path d="M9.5 5.5v3.2a2.2 2.2 0 0 0 4.4 0V5.5" fill="none" stroke="var(--bg)" stroke-width="1.6" stroke-linecap="round" />
    </svg>
  );
}
