import { store } from '../state/store';

export function LiveBadge() {
  const l = store.live.value;
  if (l.mode !== 'served') return null;
  const on = l.agentEditing;
  return (
    <div class={`up-live ${on ? 'is-on' : ''} ${l.connected ? '' : 'is-off'}`} aria-live="polite">
      <span class="up-live-dot" />
      <span class="up-live-text">{on ? 'Agent is editing' : l.connected ? 'Live' : 'Reconnecting'}</span>
    </div>
  );
}
