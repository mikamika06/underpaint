import { createPortal, type ComponentChildren } from 'preact';
import { useLayoutEffect, useRef, useState, useEffect } from 'preact/hooks';
import { layerRoot, place, pushLayer, boxOf, type Placement, type Box, type Side } from './layer';
import './popover.css';

export interface PopoverProps {
  open: boolean;
  anchor: Element | Box | null;
  onClose: () => void;
  placement?: Placement;
  offset?: number;
  width?: number;
  class?: string;
  children: ComponentChildren;
  focus?: boolean;
  role?: string;
  label?: string;
}

export function Popover(p: PopoverProps) {
  if (!p.open) return null;
  return createPortal(<PopoverBody {...p} />, layerRoot());
}

function PopoverBody({ anchor, onClose, placement = 'bottom-start', offset = 6, width, class: cls, children, focus = true, role = 'dialog', label }: PopoverProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ x: number; y: number; side: Side } | null>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => {
      const a = anchor instanceof Element ? boxOf(anchor) : anchor;
      if (!a) return;
      const r = el.getBoundingClientRect();
      setPos(place(a, { w: r.width, h: r.height }, placement, offset));
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    window.addEventListener('resize', measure);
    return () => {
      ro.disconnect();
      window.removeEventListener('resize', measure);
    };
  }, [anchor, placement, offset]);

  useEffect(() => {
    const pop = pushLayer({
      el: () => ref.current,
      anchor: () => (anchor instanceof Element ? anchor : null),
      close: () => closeRef.current(),
    });
    const prev = document.activeElement as HTMLElement | null;
    if (focus) {
      requestAnimationFrame(() => {
        const el = ref.current;
        if (!el) return;
        const f = el.querySelector<HTMLElement>('[data-autofocus]') ?? el;
        f.focus({ preventScroll: true });
      });
    }
    return () => {
      pop();
      if (focus && prev && ref.current?.contains(document.activeElement)) prev.focus({ preventScroll: true });
    };
  }, []);

  const style: Record<string, string> = {
    left: `${pos?.x ?? -9999}px`,
    top: `${pos?.y ?? -9999}px`,
  };
  if (width) style.width = `${width}px`;
  return (
    <div
      ref={ref}
      class={`up-pop ${cls ?? ''}`}
      data-side={pos?.side ?? 'bottom'}
      data-ready={pos ? '1' : '0'}
      style={style}
      tabIndex={-1}
      role={role as 'dialog'}
      aria-label={label}
      onPointerDown={(e) => e.stopPropagation()}
    >
      {children}
    </div>
  );
}
