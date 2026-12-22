import type { ComponentChildren } from 'preact';
import { useState } from 'preact/hooks';
import { Icon } from './Icon';
import './section.css';

export interface SectionProps {
  title: ComponentChildren;
  actions?: ComponentChildren;
  children?: ComponentChildren;
  collapsible?: boolean;
  defaultOpen?: boolean;
  empty?: boolean;
  class?: string;
  id?: string;
}

export function Section({ title, actions, children, collapsible, defaultOpen = true, empty, class: cls, id }: SectionProps) {
  const [open, setOpen] = useState(defaultOpen);
  const showBody = (!collapsible || open) && !empty && children != null;
  return (
    <section class={`up-section ${showBody ? '' : 'is-flat'} ${cls ?? ''}`} data-section={id}>
      <header class="up-section-head">
        {collapsible ? (
          <button type="button" class="up-section-title is-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>
            <span>{title}</span>
            <Icon name={open ? 'chevron-down' : 'chevron-right'} size={12} class="up-section-chev" />
          </button>
        ) : (
          <h3 class="up-section-title">{title}</h3>
        )}
        {actions && <div class="up-section-actions">{actions}</div>}
      </header>
      {showBody && <div class="up-section-body">{children}</div>}
    </section>
  );
}

export function Row({ children, class: cls, label }: { children: ComponentChildren; class?: string; label?: string }) {
  return (
    <div class={`up-row ${label ? 'has-label' : ''} ${cls ?? ''}`}>
      {label && <span class="up-row-label">{label}</span>}
      {children}
    </div>
  );
}
