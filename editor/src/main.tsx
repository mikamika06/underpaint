import { render } from 'preact';
import './main.css';

function App() {
  return (
    <div class="app">
      <header class="topbar">Underpaint</header>
      <aside class="left" />
      <main class="canvas-host" />
      <aside class="right" />
    </div>
  );
}

render(<App />, document.getElementById('app')!);
