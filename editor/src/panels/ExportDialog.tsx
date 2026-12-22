import { signal } from '@preact/signals';

export const exportOpen = signal(false);

export function openExport(): void {
  exportOpen.value = true;
}

export function ExportDialogHost() {
  return null;
}
