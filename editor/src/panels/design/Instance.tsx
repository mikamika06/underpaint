import { store } from '../../state/store';
import type { Op } from '../../state/types';
import { Section, Row, Button, Select, Switch, TextField, Icon } from '../../ui';
import { common, propOf, setProps, components, leftTab, type Target, type ComponentJson } from '../model';
import { isInstance, kindOf } from './context';

interface Param {
  name: string;
  kind: 'variant' | 'bool' | 'text';
  values: string[];
  def: string;
}

export function paramsOf(c: ComponentJson): Param[] {
  return c.params.map(([name, def]) => {
    if (def.includes('|')) {
      const values = def.split('|');
      return { name, kind: 'variant' as const, values, def: values[0] };
    }
    if (def === 'true' || def === 'false') return { name, kind: 'bool' as const, values: ['true', 'false'], def };
    return { name, kind: 'text' as const, values: [], def: def.replace(/^"|"$/g, '') };
  });
}

function firstTextParam(ps: Param[]): string | null {
  return ps.find((p) => p.kind === 'text')?.name ?? null;
}

function valueOf(t: Target, p: Param, first: string | null): string {
  const v = propOf(t, p.name) ?? t.rn?.instance?.props[p.name] ?? null;
  if (v != null) return v.replace(/^"|"$/g, '');
  if (p.name === first && t.info?.content != null) return t.info.content;
  return p.def;
}

export function InstanceSection({ list }: { list: Target[] }) {
  if (!list.length || !list.every(isInstance)) return null;
  const kind = common(list, kindOf);
  if (kind === 'mixed' || !kind) {
    return (
      <Section title="Instances">
        <p class="up-note">Instances of different components. Select one kind to edit its properties.</p>
      </Section>
    );
  }
  const comp = components.value.find((c) => c.name === kind);
  const ps = comp ? paramsOf(comp) : [];
  const first = firstTextParam(ps);
  const overrides = list.some((t) => (t.info?.props ?? []).some(([k]) => k.includes('.')));
  const write = (p: Param, v: string) => {
    if (p.name === first && list.every((t) => t.info?.content != null && propOf(t, p.name) == null)) {
      store.apply(list.map((t) => ({ op: 'text', id: t.ref.id, value: v }) as Op));
      return;
    }
    const val = v === p.def ? null : p.kind === 'text' ? `"${v}"` : v;
    setProps(list, { [p.name]: val }, undefined, `param:${p.name}`);
  };
  return (
    <Section
      title={
        <span class="up-inst-title">
          <Icon name="diamond" size={14} />
          {kind}
        </span>
      }
      actions={
        <>
          {overrides && (
            <Button
              icon="rotate-ccw"
              tip="Reset overrides"
              onClick={() => setProps(list, (t) => Object.fromEntries((t.info?.props ?? []).filter(([k]) => k.includes('.')).map(([k]) => [k, null])))}
            />
          )}
          <Button icon="component" tip="Show component in Assets" onClick={() => (leftTab.value = 'assets')} />
        </>
      }
      class="up-inst"
    >
      {components.value.length > 1 && (
        <Row label="Swap">
          <Select
            value={kind}
            icon="component"
            options={components.value.map((c) => ({ value: c.name, label: c.name }))}
            onChange={(v) => v !== kind && store.apply(list.map((t) => ({ op: 'set', id: t.ref.id, kind: v, props: {} }) as Op))}
          />
        </Row>
      )}
      {!comp && <p class="up-note">The component {kind} is not defined in this file or its imports.</p>}
      {ps.map((p) => {
        const v = common(list, (t) => valueOf(t, p, first));
        if (p.kind === 'variant')
          return (
            <Row label={p.name}>
              <Select value={v === 'mixed' ? 'mixed' : v} options={p.values.map((x) => ({ value: x, label: x }))} onChange={(nv) => write(p, nv)} />
            </Row>
          );
        if (p.kind === 'bool')
          return (
            <Row label={p.name}>
              <Switch checked={v === 'true'} onChange={(c) => write(p, c ? 'true' : 'false')} />
              <span class="up-row-spacer" />
            </Row>
          );
        return (
          <Row label={p.name}>
            <TextField value={v === 'mixed' ? '' : v ?? ''} placeholder={v === 'mixed' ? 'Mixed' : p.def} onChange={(nv) => write(p, nv)} />
          </Row>
        );
      })}
    </Section>
  );
}
