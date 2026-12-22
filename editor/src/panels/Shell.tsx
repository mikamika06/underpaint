import type { ComponentChildren } from 'preact';
import { useEffect, useState } from 'preact/hooks';
import { store } from '../state/store';
import { UiLayer, Button, Icon } from '../ui';
import { TopBar, type TopBarProps } from './TopBar';
import { LeftPanel } from './LeftPanel';
import { RightPanel } from './RightPanel';
import { Toolbar } from './Toolbar';
import { ExportDialogHost } from './ExportDialog';
import { ChecksPanel, startChecks } from './ChecksPanel';
import { LayersSheetTree } from './LayersSheet';
import { registerEditorCommands } from './commands';
import { showLeft, showRight } from './model';
import { isPhone, isNarrow } from './screen';
import './shell.css';

export interface ShellProps extends TopBarProps {
  canvas: ComponentChildren;
  overlay?: ComponentChildren;
}

export function Shell(p: ShellProps) {
  const [sheet, setSheet] = useState<null | 'layers' | 'checks'>(null);
  useEffect(() => {
    const a = registerEditorCommands();
    const b = startChecks();
    return () => {
      a();
      b();
    };
  }, []);
  const phone = isPhone.value;
  const narrow = isNarrow.value && !phone;
  const left = showLeft.value && !phone;
  const right = showRight.value && !phone;
  return (
    <div class={`up-shell ${phone ? 'is-phone' : ''} ${narrow ? 'is-narrow' : ''} ${left ? 'has-left' : ''} ${right && !narrow ? 'has-right' : ''} ${right && narrow ? 'has-float' : ''}`}>
      <TopBar {...p} onSheet={setSheet} />
      {left && (
        <aside class="up-shell-left" aria-label="Layers and assets">
          <LeftPanel />
        </aside>
      )}
      <main class="up-shell-stage">
        {p.canvas}
        {!phone && store.active.value && <Toolbar />}
        {p.overlay}
      </main>
      {right && (
        <aside class={`up-shell-right ${narrow ? 'is-floating' : ''}`} aria-label="Design, code and checks">
          <RightPanel />
        </aside>
      )}
      {phone && sheet && (
        <div class="up-sheet-scrim" onClick={() => setSheet(null)}>
          <div class="up-sheet" role="dialog" aria-label={sheet === 'layers' ? 'Layers' : 'Checks'} onClick={(e) => e.stopPropagation()}>
            <div class="up-sheet-grip" />
            <div class="up-sheet-head">
              <span>{sheet === 'layers' ? 'Layers' : 'Checks'}</span>
              <Button icon="x" size="lg" aria-label="Close" onClick={() => setSheet(null)} />
            </div>
            <div class="up-sheet-body">{sheet === 'layers' ? <LayersSheetTree onPick={() => setSheet(null)} /> : <ChecksPanel />}</div>
          </div>
        </div>
      )}
      <ExportDialogHost />
      <UiLayer />
    </div>
  );
}

export function EmptyStage({ onOpen }: { onOpen?: () => void }) {
  return (
    <div class="up-empty-stage">
      <Icon name="file" size={24} />
      <p>No document open</p>
      {onOpen && (
        <Button variant="secondary" icon="folder-open" onClick={onOpen}>
          Open a file
        </Button>
      )}
    </div>
  );
}
