import { keyParts, isMac } from './keys';
import './kbd.css';

export function Kbd({ keys, tone }: { keys: string; tone?: 'inverse' | 'plain' }) {
  const parts = keyParts(keys);
  return (
    <span class={`up-kbd ${tone ? `up-kbd-${tone}` : ''}`}>
      {isMac ? parts.join('') : parts.join('+')}
    </span>
  );
}
