import { render } from 'preact';
import { useEffect } from 'preact/hooks';
import './main.css';
import { Canvas } from './canvas/Canvas';
import { store } from './state/store';
import { boot } from './state/boot';

function App() {
  useEffect(() => {
    boot().then((r) => {
      (window as unknown as { __upBoot: unknown }).__upBoot = r;
      requestAnimationFrame(() => store.fitAll(false));
    });
  }, []);
  return (
    <div class="app">
      <header class="topbar" />
      <aside class="left" />
      <main class="stage">
        <Canvas />
      </main>
      <aside class="right" />
    </div>
  );
}

render(<App />, document.getElementById('app')!);
