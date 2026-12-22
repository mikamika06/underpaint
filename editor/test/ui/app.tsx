import { render } from 'preact';
import '../../src/theme/theme';
import { store } from '../../src/state/store';
import { Shell } from '../../src/panels/Shell';
import { MiniCanvas } from './MiniCanvas';
import { mockCore } from './mockcore';
import wallet from './docs/wallet.up';
import './app.css';

store.setCore(mockCore());
const params = new URLSearchParams(location.search);
store.open(wallet, { name: 'wallet.up', path: params.get('served') ? 'wallet.up' : null });
if (params.get('served')) store.live.value = { ...store.live.value, mode: 'served', connected: true };

(window as unknown as { __up: unknown }).__up = { store };

function App() {
  return <Shell canvas={<MiniCanvas />} onHome={() => {}} onOpenFile={() => {}} onNewFile={() => {}} />;
}

render(<App />, document.getElementById('app')!);
requestAnimationFrame(() => store.fitAll(false));
