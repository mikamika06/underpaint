import type { ComponentChildren, ButtonHTMLAttributes } from 'preact';
import { Icon, type IconName } from './Icon';
import { tipProps } from './Tooltip';
import type { Placement } from './layer';
import './button.css';

type Variant = 'ghost' | 'secondary' | 'primary' | 'danger';

export interface ButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'icon' | 'size'> {
  variant?: Variant;
  size?: 'sm' | 'md' | 'lg';
  icon?: IconName;
  iconRight?: IconName;
  tip?: string;
  kbd?: string;
  tipSide?: Placement;
  active?: boolean;
  children?: ComponentChildren;
}

export function Button({ variant = 'ghost', size = 'md', icon, iconRight, tip, kbd, tipSide, active, children, class: cls, ...rest }: ButtonProps) {
  const iconOnly = !children;
  const t = tip ? tipProps(tip, kbd, tipSide) : {};
  return (
    <button
      type="button"
      class={`up-btn up-btn-${variant} up-btn-${size} ${iconOnly ? 'up-btn-icon' : ''} ${active ? 'is-active' : ''} ${cls ?? ''}`}
      aria-pressed={active === undefined ? undefined : active}
      {...t}
      {...rest}
    >
      {icon && <Icon name={icon} size={size === 'sm' ? 14 : 16} />}
      {children != null && <span class="up-btn-label">{children}</span>}
      {iconRight && <Icon name={iconRight} size={12} class="up-btn-trail" />}
    </button>
  );
}

export function IconButton(p: ButtonProps & { icon: IconName; tip: string }) {
  return <Button {...p} />;
}
