import { useEffect, useRef } from 'preact/hooks';
import { store, keyOf, nodeRect } from '../../src/state/store';
import type { RNode } from '../../src/state/types';

function css(c: string | undefined): string {
  if (!c) return 'none';
  const h = c.replace('#', '');
  if (h.length === 8) return `rgba(${parseInt(h.slice(0, 2), 16)},${parseInt(h.slice(2, 4), 16)},${parseInt(h.slice(4, 6), 16)},${(parseInt(h.slice(6, 8), 16) / 255).toFixed(3)})`;
  return c;
}

export function MiniCanvas() {
  const host = useRef<HTMLDivElement>(null);
  const t = store.tree.value;
  const v = store.viewport.value;
  const sel = store.selection.value;
  const hov = store.hover.value;
  useEffect(() => {
    const el = host.current!;
    const ro = new ResizeObserver(() => (store.canvasSize.value = { w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    store.canvasSize.value = { w: el.clientWidth, h: el.clientHeight };
    const off = store.on('zoom-to', ({ rect, padding, maxZoom }) => store.setViewport(store.viewportFor(rect, padding, maxZoom)));
    return () => {
      ro.disconnect();
      off();
    };
  }, []);
  const nodes = t?.nodes ?? [];
  const pick = (n: RNode, e: MouseEvent) => {
    e.stopPropagation();
    let target = n;
    if (!(e.metaKey || e.ctrlKey)) {
      const chain = [n, ...store.ancestors(n)];
      const top = chain[chain.length - 1];
      const selectedChain = chain.find((c) => store.isSelected(c));
      const idx = selectedChain ? chain.indexOf(selectedChain) : chain.length - 1;
      target = chain[Math.max(0, idx - 1)] ?? top;
      if (chain.length > 1 && !selectedChain) target = chain[chain.length - 2];
    }
    store.select([{ id: target.id, sub: target.sub }], e.shiftKey ? 'toggle' : 'replace');
  };
  return (
    <div
      ref={host}
      class="mini-canvas"
      style={{ background: css(t?.bg) }}
      onClick={() => store.clearSelection()}
      onWheel={(e) => {
        e.preventDefault();
        if (e.ctrlKey || e.metaKey) {
          const r = host.current!.getBoundingClientRect();
          store.zoomAt({ x: e.clientX - r.left, y: e.clientY - r.top }, store.viewport.value.zoom * Math.exp(-e.deltaY * 0.01));
        } else store.panBy(-e.deltaX, -e.deltaY);
      }}
    >
      <svg width="100%" height="100%">
        <g transform={`scale(${v.zoom}) translate(${-v.x} ${-v.y})`}>
          {nodes.map((n) => {
            if (!n.visible) return null;
            const r = nodeRect(n);
            const fill = n.fills[0];
            const info = n.kind === 'text' ? store.node(n.id, n.sub) : null;
            const size = parseFloat(info?.props.find((p) => p[0] === 'size')?.[1] ?? '15') || 15;
            const weight = info?.props.find((p) => p[0] === 'weight')?.[1] ?? '400';
            const color = info?.props.find((p) => p[0] === 'color')?.[1];
            return (
              <g key={keyOf(n)} opacity={n.opacity} onClick={(e) => pick(n, e as unknown as MouseEvent)} onPointerEnter={() => store.setHover(n)} onPointerLeave={() => store.setHover(null)}>
                {n.kind !== 'text' && (
                  <rect
                    x={r.x}
                    y={r.y}
                    width={r.w}
                    height={r.h}
                    rx={Math.min(n.radius[0], r.h / 2, r.w / 2)}
                    fill={fill && fill.t === 'solid' ? css(fill.c) : fill && fill.t === 'linear' ? css(fill.stops[0][1]) : 'transparent'}
                    stroke={n.strokes[0] && n.strokes[0].paint.t === 'solid' ? css(n.strokes[0].paint.c) : 'none'}
                  />
                )}
                {n.instance && (
                  <text x={r.x + r.w / 2} y={r.y + r.h / 2 + 5} text-anchor="middle" font-size="15" font-weight="600" fill="#fff" font-family="Inter UI">
                    {String(n.instance.props.label ?? store.node(n.id)?.content ?? n.instance.props.title ?? n.instance.of)}
                  </text>
                )}
                {n.kind === 'text' && (
                  <text x={r.x} y={r.y + size * 1.05} font-size={size} font-weight={weight} fill={color && color.startsWith('#') ? color : color ? '#0B0B0C' : '#0B0B0C'} font-family="Inter UI">
                    {info?.content ?? ''}
                  </text>
                )}
              </g>
            );
          })}
          {(t?.frames ?? []).map((id) => {
            const n = store.index.value.get(`${id}`);
            if (!n) return null;
            const r = nodeRect(n);
            return (
              <text x={r.x} y={r.y - 8 / v.zoom} font-size={11 / v.zoom} fill="#6B6B76" font-family="Inter UI" font-weight="500">
                {n.name ?? n.kind}
              </text>
            );
          })}
          {hov && !sel.some((s) => s.id === hov.id) && (() => {
            const n = store.index.value.get(keyOf(hov));
            if (!n) return null;
            const r = nodeRect(n);
            return <rect x={r.x} y={r.y} width={r.w} height={r.h} fill="none" stroke="var(--accent)" stroke-width={1.5 / v.zoom} pointer-events="none" />;
          })()}
          {sel.map((s) => {
            const n = store.index.value.get(keyOf(s));
            if (!n) return null;
            const r = nodeRect(n);
            const hs = 7 / v.zoom;
            return (
              <g pointer-events="none">
                <rect x={r.x} y={r.y} width={r.w} height={r.h} fill="none" stroke="var(--accent)" stroke-width={1.5 / v.zoom} />
                {[[r.x, r.y], [r.x + r.w, r.y], [r.x, r.y + r.h], [r.x + r.w, r.y + r.h]].map(([x, y]) => (
                  <rect x={x - hs / 2} y={y - hs / 2} width={hs} height={hs} fill="#fff" stroke="var(--accent)" stroke-width={1 / v.zoom} />
                ))}
              </g>
            );
          })}
        </g>
      </svg>
    </div>
  );
}
