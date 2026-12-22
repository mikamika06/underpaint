import { serve, launch, openEditor, settle, assert } from './lib.mjs';

const { srv, url } = await serve();
const browser = await launch();
const { page, errors } = await openEditor(browser, url, { dpr: 1 });
const asked = [];
page.on('request', (r) => asked.push(new URL(r.url()).pathname));
const out = {};

out.checks = await page.evaluate(() => {
  const { store } = window.__up;
  const bad = 'screen A w=200 h=200 fill=#FFFFFF\n  col b pad=16\n    text "faint" color=#EEEEEE\n\nscreen B w=200 h=200 x=300 fill=#FFFFFF\n  col b pad=16\n    text "faint" color=#EEEEEE\n';
  window.__upOpenText(bad);
  const all = store.runChecks();
  const pages = store.active.value.doc.pages().length;
  return { defects: all.length, pages, ids: new Set(all.map((d) => d.id)).size, screens: [...new Set(all.map((d) => d.path.split('/')[0]))] };
});
assert(out.checks.ids === out.checks.defects && out.checks.screens.length === 2, 'every screen is checked');

out.png = await page.evaluate(async () => {
  const { store } = window.__up;
  window.__upOpenText('screen A w=200 h=200 fill=#FFFFFF\n  col body pad=20 gap=10\n    row pill w=80 h=30 radius=15 fill=#FF0000\n    col box w=80 h=60\n      text "one"\n      text "two"\n    image "lib:portrait-01" w=64 h=64\n    rect art w=160 h=40 fill=image(art:aura/7)\n');
  const nodes = store.tree.value.nodes;
  const pill = nodes.find((n) => n.name === 'pill');
  const bytes = store.png(pill.id, 1);
  const bmp = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
  const c = new OffscreenCanvas(bmp.width, bmp.height).getContext('2d');
  c.drawImage(bmp, 0, 0);
  return { w: bmp.width, h: bmp.height, corner: c.getImageData(0, 0, 1, 1).data[3], middle: [...c.getImageData(40, 15, 1, 1).data] };
});
assert(out.png.w === 80 && out.png.corner === 0 && out.png.middle[3] === 255, 'node png is transparent around the node');

out.retype = await page.evaluate(async () => {
  const { store } = window.__up;
  const box = store.tree.value.nodes.find((n) => n.name === 'box');
  const kids = store.tree.value.nodes.filter((n) => n.path.startsWith(box.path + '/')).map((n) => n.id);
  store.select([{ id: box.id, sub: null }]);
  const ran = store.runAction('layout-row');
  const after = store.tree.value.nodes.find((n) => n.id === box.id);
  return {
    ran,
    kind: store.active.value.doc.node(box.id).kind,
    dir: after?.layout?.dir,
    sameChildren: JSON.stringify(store.tree.value.nodes.filter((n) => n.path.startsWith(after.path + '/')).map((n) => n.id)) === JSON.stringify(kids),
    selected: store.selection.value.map((s) => s.id).includes(box.id),
  };
});
assert(out.retype.kind === 'row' && out.retype.sameChildren && out.retype.selected, 'direction change keeps the node');

await page.keyboard.press('Escape');
await page.getByText('Assets', { exact: true }).first().click();
await page.getByText('Phosphor', { exact: true }).first().click();
await page.waitForSelector('.up-as-icon[data-source^="icon \\"ph:"] svg', { timeout: 10000 });
out.icons = await page.evaluate(() => {
  const all = [...document.querySelectorAll('.up-as-icon')];
  return { listed: all.length, phosphor: all.filter((e) => e.dataset.source.startsWith('icon "ph:')).length, drawn: all.filter((e) => e.querySelector('svg path')).length };
});
assert(out.icons.phosphor === 96 && out.icons.drawn === 96, 'assets panel lists Phosphor');
assert(await page.evaluate(() => performance.getEntriesByType('resource').some((e) => e.name.endsWith('/icons/phosphor.z'))), 'phosphor pack is fetched at run time');

await page.locator('.up-as-image').first().scrollIntoViewIfNeeded();
await page.waitForFunction(() => [...document.querySelectorAll('.up-as-image img')].slice(0, 6).every((i) => i.complete && i.naturalWidth > 0), null, { timeout: 10000 });
out.images = await page.evaluate(() => ({ listed: document.querySelectorAll('.up-as-image').length, loaded: [...document.querySelectorAll('.up-as-image img')].filter((i) => i.naturalWidth > 0).length }));
assert(out.images.listed === 24, 'assets panel lists library photos');

out.requests = asked.filter((p) => p.includes('icons/') || p.includes('library/')).slice(0, 4);
out.errors = errors.filter((e) => !e.includes('404'));
console.log(JSON.stringify(out, null, 1));
await browser.close();
srv.close();
assert(out.errors.length === 0, 'no page errors: ' + out.errors.join('; '));
