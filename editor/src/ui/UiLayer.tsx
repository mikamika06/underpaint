import { createPortal } from 'preact';
import { TooltipHost } from './Tooltip';
import { ContextMenuHost } from './Menu';
import { ToastHost } from './Toast';
import { CommandPaletteHost } from './CommandPalette';
import { layerRoot } from './layer';

export function UiLayer() {
  return createPortal(
    <>
      <ContextMenuHost />
      <ToastHost />
      <CommandPaletteHost />
      <TooltipHost />
    </>,
    layerRoot(),
  );
}
