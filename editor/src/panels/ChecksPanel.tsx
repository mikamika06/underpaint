export function ChecksPanel() {
  return <div class="up-panel-empty">Checks</div>;
}

export function checksBadge(): { errors: number; warnings: number } {
  return { errors: 0, warnings: 0 };
}
