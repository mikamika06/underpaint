import type { ComponentChildren } from 'preact';
import { Icon } from './Icon';
import { tipProps } from './Tooltip';
import './toggle.css';

export interface SwitchProps {
  checked: boolean;
  onChange: (v: boolean) => void;
  label?: ComponentChildren;
  disabled?: boolean;
  tip?: string;
}

export function Switch({ checked, onChange, label, disabled, tip }: SwitchProps) {
  return (
    <label class={`up-switch ${checked ? 'is-on' : ''} ${disabled ? 'is-disabled' : ''}`} {...(tip ? tipProps(tip) : {})}>
      <button type="button" role="switch" aria-checked={checked} disabled={disabled} class="up-switch-track" onClick={() => onChange(!checked)}>
        <span class="up-switch-thumb" />
      </button>
      {label != null && <span class="up-switch-label">{label}</span>}
    </label>
  );
}

export interface CheckboxProps {
  checked: boolean | 'mixed';
  onChange: (v: boolean) => void;
  label?: ComponentChildren;
  disabled?: boolean;
}

export function Checkbox({ checked, onChange, label, disabled }: CheckboxProps) {
  return (
    <label class={`up-check ${checked ? 'is-on' : ''} ${disabled ? 'is-disabled' : ''}`}>
      <button type="button" role="checkbox" aria-checked={checked === 'mixed' ? 'mixed' : checked} disabled={disabled} class="up-check-box" onClick={() => onChange(checked !== true)}>
        {checked === true && <Icon name="check" size={12} stroke={3} />}
        {checked === 'mixed' && <Icon name="minus" size={12} stroke={3} />}
      </button>
      {label != null && <span class="up-check-label">{label}</span>}
    </label>
  );
}
