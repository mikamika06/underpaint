import { store } from '../state/store';
import { Tabs, Section, Row, Segmented, PaintRow, Button } from '../ui';
import { targets, rightTab, modes, colorTokens, docColors, pageColors, resolveColor, hexOf, setProps, type Target } from './model';
import { printPaints, parsePaints } from './format';
import { FrameSection, AlignBar, PositionSection, LayoutSection, selectionKindLabel } from './design/Layout';
import { AppearanceSection, FillSection, StrokeSection, EffectsSection } from './design/Paint';
import { TextSection } from './design/Text';
import { InstanceSection } from './design/Instance';
import { DesignMenuHost } from './design/fields';
import { kindOf, isTop } from './design/context';
import { CodePanel } from './CodePanel';
import { ChecksPanel, checksBadge } from './ChecksPanel';
import './right.css';

function PageSection() {
  const pid = store.page.value;
  const page = (store.doc as { json?: () => { pages?: { id: number; props?: [string, string][] }[] } } | null)?.json?.()?.pages?.find((p) => p.id === pid);
  store.version.value;
  const bg = page?.props?.find(([k]) => k === 'bg')?.[1] ?? null;
  const shown = bg ?? hexOf(store.tree.value?.bg ?? '#E9E9EC');
  const ms = modes.value;
  return (
    <>
      <Section title="Page">
        <PaintRow
          paint={parsePaints(shown)[0] ?? { type: 'solid', color: '#E9E9EC' }}
          resolve={resolveColor}
          tokens={colorTokens.value}
          docColors={docColors.value}
          allowTypes={['solid']}
          pickerTitle="Canvas background"
          onChange={(p, phase) => pid != null && setProps([{ ref: { id: pid, sub: null }, info: null, rn: undefined }], { bg: printPaints([p]) }, phase, 'page-bg')}
        />
      </Section>
      {ms.length > 1 && (
        <Section title="Variable mode">
          <Row>
            <Segmented
              full
              value={store.mode.value ?? ms[0]}
              label="Mode"
              options={ms.map((m) => ({ value: m, label: m[0].toUpperCase() + m.slice(1), icon: m === 'dark' ? ('moon' as const) : m === 'light' ? ('sun' as const) : undefined }))}
              onChange={(m) => store.setMode(m)}
            />
          </Row>
          <p class="up-note">Previews every token in this mode. Screens with their own mode= keep it.</p>
        </Section>
      )}
      <Section title="Colours on this page" empty={!pageColors.value.length}>
        <div class="up-swatches">
          {pageColors.value.map((c) => (
            <span
              class="up-swatch-chip"
              data-kit={c.kit || undefined}
              data-tip={c.value.startsWith('$') ? `${c.value} · ${c.hex.slice(1)}${c.kit ? ' · from the kit, read-only' : ''}` : c.hex.slice(1)}
            >
              <span class="up-swatch-dot up-checker">
                <i style={{ background: c.hex }} />
              </span>
              {c.kit && <span class="up-swatch-kit" />}
            </span>
          ))}
        </div>
        {pageColors.value.some((c) => c.kit) && (
          <p class="up-note">
            <span class="up-swatch-kit is-legend" /> Kit token, read-only
          </p>
        )}
      </Section>
    </>
  );
}

function DesignHead({ list }: { list: Target[] }) {
  const label = selectionKindLabel(list);
  const t = list[0];
  const name = list.length === 1 ? t.info?.name ?? t.rn?.name ?? null : null;
  return (
    <div class="up-design-head">
      <span class="up-design-kind">{label}</span>
      {name && <span class="up-design-name">{name}</span>}
    </div>
  );
}

function DesignTab() {
  const list = targets.value;
  if (!list.length) return <PageSection />;
  const allTop = list.every((t) => isTop(t));
  const screens = allTop && list.every((t) => kindOf(t) === 'screen');
  return (
    <>
      <DesignHead list={list} />
      <AlignBar list={list} />
      {screens && <FrameSection list={list} />}
      <InstanceSection list={list} />
      <PositionSection list={list} />
      <LayoutSection list={list} />
      <AppearanceSection list={list} />
      <TextSection list={list} />
      <FillSection list={list} />
      <StrokeSection list={list} />
      <EffectsSection list={list} />
      <ExportHint />
    </>
  );
}

function ExportHint() {
  return (
    <Section
      title="Export"
      empty
      actions={<Button icon="plus" tip="Export selection" onClick={() => import('./ExportDialog').then((m) => m.openExport())} />}
    />
  );
}

export function RightPanel() {
  const tab = rightTab.value;
  const counts = checksBadge();
  const n = counts.errors + counts.warnings;
  return (
    <div class="up-right" data-panel="right">
      <Tabs
        value={tab}
        tabs={[
          { value: 'design', label: 'Design' },
          { value: 'code', label: 'Code' },
          {
            value: 'checks',
            label: 'Checks',
            badge: n > 0 && (
              <span class={`up-tab-count ${counts.errors ? 'is-error' : 'is-warning'}`} aria-label={`${n} issues`}>
                {n}
              </span>
            ),
          },
        ]}
        onChange={(v) => (rightTab.value = v)}
      />
      <div class="up-right-body" data-tab={tab}>
        {tab === 'design' && <DesignTab />}
        {tab === 'code' && <CodePanel />}
        {tab === 'checks' && <ChecksPanel />}
      </div>
      <DesignMenuHost />
    </div>
  );
}
