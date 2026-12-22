import { store } from '../state/store';
import { Tree } from '../ui';
import { layerRows, expanded } from './LeftPanel';

export function LayersSheetTree({ onPick }: { onPick: () => void }) {
  return (
    <Tree
      rows={layerRows.value.map((r) => ({ ...r, draggable: false, droppable: false }))}
      label="Layers"
      rowHeight={40}
      onSelect={(k) => {
        const i = k.indexOf(':');
        const ref = i < 0 ? { id: Number(k), sub: null } : { id: Number(k.slice(0, i)), sub: k.slice(i + 1) };
        store.select([ref]);
        store.fitSelection();
        onPick();
      }}
      onToggle={(k) => {
        const open = new Set(expanded.value);
        if (open.has(k)) open.delete(k);
        else open.add(k);
        expanded.value = open;
      }}
    />
  );
}
