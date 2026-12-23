import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { here } from './lib.mjs';

const out = process.argv[2] ?? join(here, 'out');
let failed = 0;
for (const [name, args] of [
  ['interaction', [join(here, 'interact.mjs'), join(out, 'interact')]],
  ['live sync', [join(here, 'live.mjs'), join(out, 'live')]],
  ['file written after load', [join(here, 'serve-late.mjs'), join(out, 'serve-late')]],
  ['kit in the panels', [join(here, 'kit-panels.mjs'), join(out, 'kit-panels')]],
  ['static build', [join(here, 'static.mjs'), join(out, 'static')]],
]) {
  console.log(`== ${name}`);
  const r = spawnSync(process.execPath, args, { stdio: 'inherit' });
  if (r.status !== 0) failed++;
}
process.exit(failed ? 1 : 0);
