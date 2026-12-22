import { useRef, useState } from 'preact/hooks';
import { store } from '../../state/store';
import { Section, Row, Button, Select, Segmented, Popover, Checkbox, NumberField, Icon, type Option } from '../../ui';
import { common, commonProp, propOf, setProps, fmt, num, resolveValue, docJson, type Target } from '../model';
import { PropNumber, openMenu } from './fields';
import { TEXTY, kindOf } from './context';

export const FONTS: { name: string; generic: string; group: string }[] = [
  { name: 'Inter', generic: 'sans-serif', group: 'Sans' },
  { name: 'Geist', generic: 'sans-serif', group: 'Sans' },
  { name: 'Manrope', generic: 'sans-serif', group: 'Sans' },
  { name: 'Plus Jakarta Sans', generic: 'sans-serif', group: 'Sans' },
  { name: 'DM Sans', generic: 'sans-serif', group: 'Sans' },
  { name: 'Space Grotesk', generic: 'sans-serif', group: 'Sans' },
  { name: 'Instrument Serif', generic: 'serif', group: 'Serif' },
  { name: 'Fraunces', generic: 'serif', group: 'Serif' },
  { name: 'Newsreader', generic: 'serif', group: 'Serif' },
  { name: 'JetBrains Mono', generic: 'monospace', group: 'Mono' },
  { name: 'Geist Mono', generic: 'monospace', group: 'Mono' },
];

const WEIGHTS: [number, string][] = [
  [100, 'Thin'],
  [200, 'Extra light'],
  [300, 'Light'],
  [400, 'Regular'],
  [500, 'Medium'],
  [600, 'Semibold'],
  [700, 'Bold'],
  [800, 'Extra bold'],
  [900, 'Black'],
];

const WEIGHT_NAMES: Record<string, number> = { thin: 100, light: 300, regular: 400, normal: 400, medium: 500, semibold: 600, bold: 700, black: 900 };

function fontCss(name: string): string {
  const f = FONTS.find((x) => x.name === name);
  return `"${name}", ${name === 'Inter' ? '"Inter UI", ' : ''}${f?.generic ?? 'sans-serif'}`;
}

function styleProps(name: string): [string, string][] {
  return docJson.value?.styles?.items?.find((s) => s.name === name)?.props ?? [];
}

function fromStyle(t: Target, key: string): string | null {
  const st = propOf(t, 'style');
  if (!st) return null;
  for (const s of st.split(',').reverse()) {
    const p = styleProps(s.trim()).find(([k]) => k === key);
    if (p) return p[1];
  }
  return null;
}

function eff(t: Target, key: string): string | null {
  return propOf(t, key) ?? fromStyle(t, key) ?? (t.info?.resolved?.[key] != null ? String(t.info.resolved[key]) : null);
}

function runSize(t: Target): number | null {
  const r = t.rn?.text?.runs[0];
  return r ? Math.round(r.size * 100) / 100 : null;
}

function weightOf(t: Target): number {
  const v = eff(t, 'weight');
  if (!v) return 400;
  const r = resolveValue(v);
  return WEIGHT_NAMES[r] ?? (num(r) ?? 400);
}

export function TextSection({ list }: { list: Target[] }) {
  const texts = list.filter((t) => TEXTY.has(kindOf(t)));
  if (texts.length !== list.length) return null;
  const family = common(list, (t) => eff(t, 'font') ?? 'Inter');
  const weight = common(list, weightOf);
  const style = commonProp(list, 'style');
  const align = common(list, (t) => eff(t, 'align') ?? 'left');
  const valign = common(list, (t) => eff(t, 'valign') ?? 'top');
  const styles = docJson.value?.styles?.items ?? [];
  const [more, setMore] = useState(false);
  const moreBtn = useRef<HTMLButtonElement>(null);
  const fontOptions: Option[] = FONTS.map((f) => ({
    value: f.name,
    label: f.name,
    group: f.group,
    preview: (label) => <span style={{ fontFamily: fontCss(f.name), fontSize: '13px' }}>{label}</span>,
  }));
  if (typeof family === 'string' && !FONTS.some((f) => f.name === family)) fontOptions.unshift({ value: family, label: family, group: 'In this file' });
  return (
    <Section
      title="Typography"
      actions={
        <>
          <Button
            icon="swatch-book"
            tip="Text styles"
            onClick={(e) =>
              openMenu(
                e.currentTarget as Element,
                styles.length
                  ? [
                      { heading: 'Styles' },
                      ...styles.map((s) => ({
                        label: s.name,
                        checked: style === s.name,
                        hint: s.props
                          .filter(([k]) => k === 'size' || k === 'weight' || k === 'font')
                          .map(([, v]) => v.replace(/"/g, ''))
                          .join(' · '),
                        run: () => setProps(list, { style: s.name }),
                      })),
                      ...(typeof style === 'string' ? [{ separator: true as const }, { label: 'Detach style', icon: 'unlink' as const, run: () => detachStyle(list) }] : []),
                    ]
                  : [{ label: 'No styles in this document', disabled: true }],
                'bottom-end',
              )
            }
          />
          <Button ref={moreBtn} icon="sliders-horizontal" tip="Type details" active={more} onClick={() => setMore(!more)} />
        </>
      }
    >
      <TextContent list={list} />
      {typeof style === 'string' && (
        <div class="up-stylechip">
          <span class="up-stylechip-aa" style={{ fontFamily: fontCss(typeof family === 'string' ? family : 'Inter') }}>
            Aa
          </span>
          <span class="up-stylechip-name">{style}</span>
          <Button icon="unlink" size="sm" tip="Detach style" onClick={() => detachStyle(list)} />
        </div>
      )}
      <Row>
        <Select
          value={family === 'mixed' ? 'mixed' : family ?? 'Inter'}
          options={fontOptions}
          searchable
          menuWidth={240}
          renderValue={(o) => <span style={{ fontFamily: o ? fontCss(o.value) : undefined }}>{o?.label ?? 'Mixed'}</span>}
          onChange={(v) => setProps(list, { font: v === 'Inter' ? null : `"${v}"` })}
        />
      </Row>
      <Row>
        <Select
          value={weight === 'mixed' ? 'mixed' : String(weight ?? 400)}
          options={WEIGHTS.map(([w, l]) => ({ value: String(w), label: l, preview: (label) => <span style={{ fontWeight: w }}>{label}</span> }))}
          onChange={(v) => setProps(list, { weight: v === '400' ? null : v })}
        />
        <PropNumber list={list} k="size" icon="a-large-small" tip="Font size" min={1} fallback={runSize} tokens={(n) => /^(text|font|size|type)/.test(n)} />
      </Row>
      <Row>
        <PropNumber list={list} k="lh" icon="baseline" tip="Line height" placeholder="Auto" min={0} precision={2} />
        <PropNumber list={list} k="tracking" icon="space" tip="Letter spacing" precision={2} fallback={() => 0} write={(v) => ({ tracking: v ? fmt(v) : null })} />
      </Row>
      <Row>
        <Segmented
          value={align === 'mixed' ? 'mixed' : (align as string) ?? 'left'}
          label="Text align"
          options={[
            { value: 'left', icon: 'align-left', tip: 'Align left' },
            { value: 'center', icon: 'align-center', tip: 'Align centre' },
            { value: 'right', icon: 'align-right', tip: 'Align right' },
            { value: 'justify', icon: 'align-justify', tip: 'Justify' },
          ]}
          onChange={(v) => setProps(list, { align: v === 'left' ? null : v })}
        />
        <Segmented
          value={valign === 'mixed' ? 'mixed' : (valign as string) ?? 'top'}
          label="Vertical align"
          options={[
            { value: 'top', icon: 'arrow-up-to-line', tip: 'Top' },
            { value: 'center', icon: 'fold-vertical', tip: 'Middle' },
            { value: 'bottom', icon: 'arrow-down-to-line', tip: 'Bottom' },
          ]}
          onChange={(v) => setProps(list, { valign: v === 'top' ? null : v })}
        />
      </Row>
      <Popover open={more} anchor={moreBtn.current} onClose={() => setMore(false)} placement="left-start" offset={20} class="up-typo-pop" label="Type details">
        <TypeDetails list={list} onClose={() => setMore(false)} />
      </Popover>
    </Section>
  );
}

function detachStyle(list: Target[]): void {
  setProps(list, (t) => {
    const st = propOf(t, 'style');
    if (!st) return null;
    const props: Record<string, string | null> = { style: null };
    for (const s of st.split(',')) for (const [k, v] of styleProps(s.trim())) if (propOf(t, k) == null) props[k] = v;
    return props;
  });
}

function TypeDetails({ list, onClose }: { list: Target[]; onClose: () => void }) {
  const tcase = commonProp(list, 'case');
  const flag = (k: string) => common(list, (t) => eff(t, k) === 'true');
  const italic = flag('italic');
  const underline = flag('underline');
  const strike = flag('strike');
  const tabular = flag('tabular');
  const maxlines = commonProp(list, 'maxlines');
  const toggle = (k: string, cur: boolean | 'mixed' | null) => setProps(list, { [k]: cur === true ? null : 'true' });
  return (
    <>
      <div class="up-pop-head">
        <span>Type details</span>
        <Button icon="x" tip="Close" onClick={onClose} />
      </div>
      <div class="up-pop-body">
        <Row label="Style">
          <Segmented
            value="none"
            label="Decoration"
            options={[
              { value: 'italic', icon: 'italic', tip: 'Italic' },
              { value: 'underline', icon: 'underline', tip: 'Underline' },
              { value: 'strike', icon: 'strikethrough', tip: 'Strikethrough' },
            ]}
            onChange={(v) => toggle(v, v === 'italic' ? italic : v === 'underline' ? underline : strike)}
          />
        </Row>
        <div class="up-flagrow">
          {italic === true && <span class="up-flag">Italic</span>}
          {underline === true && <span class="up-flag">Underline</span>}
          {strike === true && <span class="up-flag">Strikethrough</span>}
        </div>
        <Row label="Case">
          <Segmented
            value={tcase === 'mixed' ? 'mixed' : tcase ?? 'none'}
            label="Case"
            options={[
              { value: 'none', icon: 'minus', tip: 'As typed' },
              { value: 'upper', icon: 'case-upper', tip: 'Upper case' },
              { value: 'lower', icon: 'case-lower', tip: 'Lower case' },
              { value: 'title', icon: 'case-sensitive', tip: 'Title case' },
            ]}
            onChange={(v) => setProps(list, { case: v === 'none' ? null : v })}
          />
        </Row>
        <Row label="Lines">
          <NumberField
            icon="list-ordered"
            tip="Maximum lines (truncate with an ellipsis)"
            value={maxlines === 'mixed' ? 'mixed' : num(maxlines)}
            placeholder="No limit"
            min={0}
            onChange={(v) => setProps(list, { maxlines: v > 0 ? fmt(Math.round(v)) : null })}
          />
        </Row>
        <div class="up-row up-row-checks">
          <Checkbox checked={tabular === 'mixed' ? 'mixed' : !!tabular} onChange={(c) => setProps(list, { tabular: c ? 'true' : null })} label="Tabular numbers" />
        </div>
      </div>
    </>
  );
}

export function TextContent({ list }: { list: Target[] }) {
  if (list.length !== 1 || !TEXTY.has(kindOf(list[0]))) return null;
  const t = list[0];
  const value = t.ref.sub ? propOf(t, 'content') ?? t.info?.content ?? '' : t.info?.content ?? '';
  return (
    <div class="up-textcontent">
      <Icon name="text-cursor" size={14} />
      <textarea
        key={`${t.ref.id}:${t.ref.sub}`}
        rows={Math.min(4, Math.max(1, value.split('\n').length))}
        spellcheck={false}
        defaultValue={value}
        aria-label="Text content"
        onKeyDown={(e) => {
          if (e.key === 'Enter' && !e.shiftKey) {
            e.preventDefault();
            (e.target as HTMLTextAreaElement).blur();
          }
          if (e.key === 'Escape') {
            (e.target as HTMLTextAreaElement).value = value;
            (e.target as HTMLTextAreaElement).blur();
          }
        }}
        onBlur={(e) => {
          const v = (e.target as HTMLTextAreaElement).value;
          if (v === value) return;
          if (t.ref.sub) setProps(list, { content: v });
          else store.apply([{ op: 'text', id: t.ref.id, value: v }]);
        }}
      />
    </div>
  );
}
