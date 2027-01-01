import { readFileSync, writeFileSync, mkdirSync, copyFileSync, existsSync, readdirSync, statSync } from 'node:fs';
import { dirname, join, resolve, relative, posix } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, '..');
const out = resolve(process.argv[2] ?? join(repo, 'out', 'site'));
const BASE = 'https://apps-for-ai-agents.github.io/underpaint/';
const REPO = 'https://github.com/apps-for-ai-agents/underpaint';
const INDEXNOW_KEY = '7e953ce97fdab08c79a721693f1058dd';
const site = JSON.parse(readFileSync(join(here, 'pages.json'), 'utf8'));
const read = (p) => readFileSync(join(here, p), 'utf8');
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const md = (s) => esc(s).replace(/`([^`]+)`/g, '<code>$1</code>');
const plain = (s) => s.replace(/`([^`]+)`/g, '$1');
const today = new Date().toISOString().slice(0, 10);

const lastmod = (files) => {
  let best = '';
  for (const f of files) {
    try {
      const d = execFileSync('git', ['log', '-1', '--format=%cs', '--', f], { cwd: repo, encoding: 'utf8' }).trim();
      if (d > best) best = d;
    } catch {}
  }
  return best || today;
};

const copy = (from, to) => {
  const src = join(repo, from);
  if (!existsSync(src)) throw new Error(`missing source asset ${from}`);
  mkdirSync(dirname(join(out, to)), { recursive: true });
  copyFileSync(src, join(out, to));
};

const css = read('assets/site.css').replace(/\n\s*/g, '\n').trim();
const jsVersion = execFileSync('git', ['hash-object', join(here, 'assets', 'site.js')], { encoding: 'utf8' }).trim().slice(0, 10);

const logo = '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="1.5" y="1.5" width="21" height="21" rx="6" fill="#ece3d3"/><path d="M1.5 14.2c4.6-.4 8.4-5.4 21-6.6v8.9a6 6 0 0 1-6 6h-9a6 6 0 0 1-6-6z" fill="#6b4a33"/><path d="M3.5 17.6c5-1.6 9.7-5.3 17.5-6.4" stroke="#ee9677" stroke-width="1.3" fill="none" stroke-linecap="round" opacity=".9"/></svg>';
const arrow = '<svg class="arrow" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 10h12M11 5l5 5-5 5"/></svg>';

const header = (root, active) => `<a class="skip" href="#main">Skip to content</a>
<header class="top"><div class="wrap">
<a class="brand" href="${root || './'}">${logo}<span>Underpaint</span></a>
<nav class="nav" aria-label="Site">
<a href="${root}gallery/"${active === 'gallery' ? ' aria-current="page"' : ''}>Gallery</a>
<a href="${root}editor/">Editor</a>
<a href="${root}benchmark/"${active === 'benchmark' ? ' aria-current="page"' : ''}>Benchmark</a>
<a class="keep" href="${root}install/"${active === 'install' ? ' aria-current="page"' : ''}>Install</a>
<a class="gh" href="${REPO}">GitHub</a>
</nav></div></header>`;

const footer = (root) => `<footer class="foot"><div class="wrap">
<div class="foot-grid">
<div><a class="brand" href="${root || './'}">${logo}<span>Underpaint</span></a><p>Figma for AI agents. Version 0.1.0, MIT licence.</p><p><a href="${REPO}">Source on GitHub</a> · <a href="${REPO}/releases/latest">Releases</a></p></div>
<div><h2>Underpaint</h2><ul>
<li><a href="${root}gallery/">Gallery of agent-designed screens</a></li>
<li><a href="${root}editor/">Editor in your browser</a></li>
<li><a href="${root}install/">Install</a></li>
<li><a href="${root}benchmark/">Benchmark against plain HTML</a></li>
</ul></div>
<div><h2>Guides</h2><ul>
<li><a href="${root}figma-alternative/">Open-source Figma alternative</a></li>
<li><a href="${root}figma-mcp/">Figma MCP or Underpaint</a></li>
<li><a href="${root}claude-code/">Design UI with Claude Code</a></li>
<li><a href="${root}export/">Export to React and HTML</a></li>
</ul></div>
<div><h2>Other agent tools</h2><ul>
<li><a href="https://apps-for-ai-agents.github.io/affiche/">Affiche, Canva for AI agents</a></li>
<li><a href="https://apps-for-ai-agents.github.io/ledge/">Ledge, 2D game levels</a></li>
<li><a href="https://apps-for-ai-agents.github.io/voxyard/">voxyard, voxel worlds</a></li>
<li><a href="https://apps-for-ai-agents.github.io/earful/">earful, music</a></li>
<li><a href="https://apps-for-ai-agents.github.io/awesome-app-mcp/">Awesome App MCP</a></li>
</ul></div>
</div>
<p class="tm">Underpaint is not affiliated with, endorsed by or connected to Figma, Inc. "Figma" is a trademark of Figma, Inc., used here only to describe what kind of tool this is.</p>
</div></footer>`;

const faqHtml = (faq) => `<div class="faq">${faq.map((f) => `
<details class="reveal"><summary>${md(f.q)}<i aria-hidden="true"></i></summary><div class="a"><p>${md(f.a)}</p></div></details>`).join('')}
</div>`;

const crumbs = (page, root) => page.path ? `<nav class="crumbs" aria-label="Breadcrumb"><a href="${root}">Underpaint</a> / <span>${esc(page.crumb)}</span></nav>` : '';

const jsonld = (page, url) => {
  const blocks = [];
  if (!page.path) blocks.push(site.software);
  if (page.faq?.length) blocks.push({ '@context': 'https://schema.org', '@type': 'FAQPage', mainEntity: page.faq.map((f) => ({ '@type': 'Question', name: plain(f.q), acceptedAnswer: { '@type': 'Answer', text: plain(f.a) } })) });
  if (page.path) blocks.push({ '@context': 'https://schema.org', '@type': 'BreadcrumbList', itemListElement: [{ '@type': 'ListItem', position: 1, name: 'Underpaint', item: BASE }, { '@type': 'ListItem', position: 2, name: page.crumb, item: url }] });
  return blocks.map((b) => `<script type="application/ld+json">${JSON.stringify(b)}</script>`).join('\n');
};

const head = (page, root, url) => {
  const og = site.og;
  return `<!doctype html>
<html lang="en" class="no-js">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(page.title)}</title>
<meta name="description" content="${esc(page.description)}">
${page.noindex ? '<meta name="robots" content="noindex">\n' : `<link rel="canonical" href="${url}">\n`}<meta name="theme-color" content="#11100e">
<link rel="icon" href="${root}favicon.svg" type="image/svg+xml">
<link rel="preload" href="${root}assets/dm-sans.woff2" as="font" type="font/woff2" crossorigin>
${(page.preload || []).map((p) => `<link rel="preload" href="${root}${p}" as="image" fetchpriority="high">`).join('\n')}
<meta property="og:type" content="website">
<meta property="og:site_name" content="Underpaint">
<meta property="og:title" content="${esc(page.ogTitle || page.title)}">
<meta property="og:description" content="${esc(page.ogDescription || page.description)}">
<meta property="og:url" content="${url}">
<meta property="og:image" content="${BASE}${og.image}">
<meta property="og:image:width" content="${og.width}">
<meta property="og:image:height" content="${og.height}">
<meta property="og:image:alt" content="${esc(og.alt)}">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="${esc(page.ogTitle || page.title)}">
<meta name="twitter:description" content="${esc(page.ogDescription || page.description)}">
<meta name="twitter:image" content="${BASE}${og.image}">
<meta name="twitter:image:alt" content="${esc(og.alt)}">
${page.noindex ? '' : jsonld(page, url)}
<script>document.documentElement.className="js"</script>
<style>${css.replaceAll('{{root}}', root)}</style>
<script type="module" src="${root}assets/site.js?v=${jsVersion}"></script>
<script data-goatcounter="https://mikamika06.goatcounter.com/count" async src="https://gc.zgo.at/count.js"></script>
</head>`;
};

const hl = (line) => {
  const e = esc(line);
  return e
    .replace(/(&quot;[^&]*?&quot;)/g, '<span class="s">$1</span>')
    .replace(/^(\s*)([a-zA-Z]+)/, '$1<span class="k">$2</span>')
    .replace(/(\$[a-z.]+)/g, '<span class="t">$1</span>');
};

const humUp = () => {
  const lines = readFileSync(join(repo, 'gallery', 'docs', 'hum.up'), 'utf8').split('\n');
  const start = lines.findIndex((l) => l.startsWith('screen NowPlaying'));
  if (start < 0) throw new Error('screen NowPlaying not found in gallery/docs/hum.up');
  const slice = lines.slice(start, start + 36);
  return `<ol style="--start:${start}">${slice.map((l, i) => `<li${/text title|image cover|row pause/.test(l) ? ' class="hl"' : ''} style="--d:${i}">${hl(l) || ' '}</li>`).join('')}</ol>`;
};

const fill = (body, root) => body
  .replaceAll('{{root}}', root)
  .replaceAll('{{arrow}}', arrow)
  .replaceAll('{{repo}}', REPO)
  .replace('{{hum-up}}', () => humUp());

const writePage = (rel, html) => {
  const file = join(out, rel);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, html);
};

const pages = [];
for (const page of site.pages) {
  const root = page.path ? '../'.repeat(page.path.split('/').filter(Boolean).length) : '';
  const url = BASE + page.path;
  let body = fill(read(`pages/${page.file}`), root);
  body = body.replace('{{faq}}', () => faqHtml(page.faq || [])).replace('{{crumbs}}', () => crumbs(page, root));
  const html = `${head(page, root, url)}
<body>
${header(root, page.nav)}
<main id="main">
${body}
</main>
${footer(root)}
</body>
</html>
`;
  writePage(join(page.path, 'index.html'), html);
  pages.push({ url, files: [`site/pages/${page.file}`, 'site/pages.json'] });
}

const galleryPage = () => {
  const src = readFileSync(join(repo, 'gallery', 'index.html'), 'utf8');
  const lede = src.match(/<p class="lede">([\s\S]*?)<\/p>/)?.[1];
  const sections = src.match(/<section class="product">[\s\S]*?<\/section>/g);
  if (!lede || !sections?.length) throw new Error('gallery/index.html has no lede or product sections');
  const fix = (h) => h
    .replace(/(href|src)="editor\/index\.html\?doc=/g, '$1="../editor/?doc=')
    .replace(/(href|src)="(?!https?:|\/|#|\.\.\/|mailto:)([^"]+)"/g, '$1="../$2"')
    .replace(/<figure class="shot">/g, '<figure class="shot reveal">');
  const g = site.gallery;
  const root = '../';
  const url = BASE + 'gallery/';
  const body = `<div class="wrap gal">
<div class="page-head" style="grid-template-columns:1fr">
<div>${crumbs(g, root)}
<h1>${esc(g.h1)}</h1>
<p class="lede">${esc(g.lede)}</p>
<p class="muted" style="max-width:52em;font-size:15px">${lede.trim()}</p>
<div class="btns"><a class="btn primary" href="../editor/?doc=kestrel">Open a design in the editor ${arrow}</a><a class="btn" href="../install/">Install</a></div>
</div></div>
${sections.map(fix).join('\n')}
</div>`;
  writePage('gallery/index.html', `${head(g, root, url)}
<body>
${header(root, 'gallery')}
<main id="main">
${body}
</main>
${footer(root)}
</body>
</html>
`);
  pages.push({ url, files: ['gallery/index.html', 'site/pages.json'] });
};
galleryPage();

const nf = site.notFound;
const absRoot = '/underpaint/';
writePage('404.html', `${head({ ...nf, noindex: true }, absRoot, BASE + '404.html')}
<body>
${header(absRoot)}
<main id="main" class="nf"><div>
<h1>${esc(nf.h1)}</h1>
<p class="muted">${esc(nf.lede)}</p>
<div class="btns" style="justify-content:center;margin-top:30px"><a class="btn primary" href="${absRoot}">Underpaint home</a><a class="btn" href="${absRoot}install/">Install</a><a class="btn" href="${REPO}">Repository</a></div>
</div></main>
${footer(absRoot)}
</body>
</html>
`);

copy('site/assets/site.js', 'assets/site.js');
copy('site/assets/dm-sans.woff2', 'assets/dm-sans.woff2');
copy('site/assets/favicon.svg', 'favicon.svg');
for (const f of readdirSync(join(here, 'media'))) copy(`site/media/${f}`, `media/${f}`);
copy('hero/hero.mp4', 'media/session.mp4');
copy('docs/bench.webp', 'media/bench.webp');

writeFileSync(join(out, `${INDEXNOW_KEY}.txt`), INDEXNOW_KEY);
writeFileSync(join(out, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${pages.map((p) => `<url><loc>${p.url}</loc><lastmod>${lastmod(p.files)}</lastmod></url>`).join('\n')}
<url><loc>${BASE}editor/</loc><lastmod>${lastmod(['editor/src', 'editor/index.html'])}</lastmod></url>
</urlset>
`);
writeFileSync(join(out, 'llms.txt'), read('llms.txt'));

const missing = [];
const walk = (dir) => {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) { if (name !== 'editor' && !/^(kestrel|hum|tally|slate)$/.test(name)) walk(p); continue; }
    if (!name.endsWith('.html') || dir.includes(`${out}/editor`)) continue;
    const html = readFileSync(p, 'utf8');
    const refs = [...html.matchAll(/(?:src|href|poster|data-src|data-under)="([^"]+)"/g), ...html.matchAll(/url\("?([^")]+)"?\)/g)].map((m) => m[1]);
    for (const ref of refs) {
      if (/^(https?:|mailto:|#|data:)/.test(ref)) continue;
      const clean = ref.split('#')[0].split('?')[0];
      if (!clean) continue;
      let target = clean.startsWith('/underpaint/') ? join(out, clean.slice('/underpaint/'.length)) : resolve(dirname(p), clean);
      if (clean.endsWith('/') || (existsSync(target) && statSync(target).isDirectory())) target = join(target, 'index.html');
      if (!existsSync(target)) missing.push(`${relative(out, p)} -> ${ref}`);
    }
  }
};
walk(out);
if (missing.length) {
  console.error(`missing assets or pages:\n  ${[...new Set(missing)].join('\n  ')}`);
  process.exit(1);
}
console.log(`site: ${pages.length} pages, 404, sitemap.xml, llms.txt, IndexNow key; every local reference resolves`);
