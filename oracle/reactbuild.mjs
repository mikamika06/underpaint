import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = process.env.UNDERPAINT || join(root, 'target', 'release', 'underpaint');
const deps = resolve(process.env.REACT_DEPS || join(here, '.react-deps'));
const out = resolve(process.argv.find((a, i) => process.argv[i - 1] === '--out') || join(here, 'reactbuild-out'));
const inputs = process.argv.slice(2).filter((a, i, all) => a !== '--out' && all[i - 1] !== '--out');
const files = [];
for (const p of inputs.length ? inputs : [join(root, 'tests', 'corpus-tuning'), join(root, 'tests', 'corpus-holdout'), join(root, 'tests', 'export-cases')]) {
  const abs = resolve(p);
  if (statSync(abs).isDirectory()) for (const f of readdirSync(abs).sort()) f.endsWith('.up') && files.push(join(abs, f));
  else files.push(abs);
}

function run(cmd, args, cwd) {
  return execFileSync(cmd, args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 28 });
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
const rows = [];
for (const file of files) {
  const name = `${basename(dirname(file))}-${basename(file, '.up')}`;
  const proj = join(out, name);
  const t = Date.now();
  const row = { case: name, components: 0, componentCalls: 0, instances: 0, ok: false };
  try {
    run(bin, ['export', file, '--to', 'react', '-o', proj]);
    const pkg = JSON.parse(readFileSync(join(proj, 'package.json'), 'utf8'));
    const have = JSON.parse(readFileSync(join(deps, 'node_modules', '.underpaint-stamp.json'), 'utf8'));
    for (const k of ['dependencies', 'devDependencies']) for (const [n, v] of Object.entries(pkg[k] || {})) if (have[k][n] !== v) throw new Error(`dependency ${n}@${v} missing in ${deps}; run pixeldiff.mjs first`);
    symlinkSync(join(deps, 'node_modules'), join(proj, 'node_modules'), 'dir');
    const comps = existsSync(join(proj, 'src', 'components')) ? readdirSync(join(proj, 'src', 'components')) : [];
    row.components = comps.length;
    const screens = readdirSync(join(proj, 'src', 'screens')).map((f) => readFileSync(join(proj, 'src', 'screens', f), 'utf8')).join('\n');
    row.componentCalls = comps.reduce((n, c) => n + (screens.match(new RegExp(`<${basename(c, '.tsx')}[ >/]`, 'g')) || []).length, 0);
    const src = readFileSync(file, 'utf8');
    const defs = [...src.matchAll(/^component (\w+)/gm)].map((m) => m[1]);
    row.definedComponents = defs.length;
    run(join(proj, 'node_modules', '.bin', 'tsc'), ['-p', proj], proj);
    run(join(proj, 'node_modules', '.bin', 'vite'), ['build', '--logLevel', 'error'], proj);
    row.ok = true;
  } catch (e) {
    row.error = `${e.message}\n${e.stdout || ''}${e.stderr || ''}`.slice(0, 2000);
  }
  row.ms = Date.now() - t;
  rows.push(row);
  console.log(`${row.ok ? 'ok  ' : 'FAIL'} ${name} components ${row.components}/${row.definedComponents} calls ${row.componentCalls} ${(row.ms / 1000).toFixed(1)} s${row.error ? '\n' + row.error : ''}`);
}
writeFileSync(join(out, 'reactbuild.json'), JSON.stringify(rows, null, 2));
const ok = rows.filter((r) => r.ok).length;
console.log(`\n${ok}/${rows.length} projects pass tsc + vite build; components ${rows.reduce((n, r) => n + r.components, 0)} of ${rows.reduce((n, r) => n + (r.definedComponents || 0), 0)} defined, ${rows.reduce((n, r) => n + r.componentCalls, 0)} component calls`);
process.exit(ok === rows.length ? 0 : 1);
