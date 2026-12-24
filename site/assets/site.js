const d = document;
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const finePointer = matchMedia('(hover: hover) and (pointer: fine)').matches;
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const ease = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
const easeOut = (t) => 1 - Math.pow(1 - t, 3);

const top = d.querySelector('.top');
const onScrollFns = new Set();
let ticking = false;
const runScroll = () => {
  ticking = false;
  if (top) top.classList.toggle('solid', scrollY > 24);
  for (const f of onScrollFns) f();
};
addEventListener('scroll', () => { if (!ticking) { ticking = true; requestAnimationFrame(runScroll); } }, { passive: true });
addEventListener('resize', () => requestAnimationFrame(runScroll), { passive: true });

const once = (els, fn, opts = {}) => {
  if (!els.length) return;
  if (!('IntersectionObserver' in window)) { els.forEach(fn); return; }
  const io = new IntersectionObserver((entries) => {
    for (const e of entries) if (e.isIntersecting) { io.unobserve(e.target); fn(e.target); }
  }, { rootMargin: opts.margin || '0px 0px -12% 0px', threshold: opts.threshold || 0 });
  els.forEach((el) => io.observe(el));
};

const inView = (el, fn, margin = '0px') => {
  if (!('IntersectionObserver' in window)) { fn(true); return; }
  new IntersectionObserver((es) => es.forEach((e) => fn(e.isIntersecting)), { rootMargin: margin }).observe(el);
};

once([...d.querySelectorAll('.reveal')], (el) => el.classList.add('in'));
once([...d.querySelectorAll('.bars')], (el) => el.classList.add('in'), { margin: '0px 0px -20% 0px' });

const rng = (seed) => {
  let s = seed >>> 0;
  return () => { s |= 0; s = (s + 0x6d2b79f5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
};

const painter = (canvas, under, seed, rows) => {
  const W = (canvas.width = under.naturalWidth);
  const H = (canvas.height = under.naturalHeight);
  const ctx = canvas.getContext('2d');
  const r = rng(seed);
  const band = H / rows;
  const strokes = [];
  for (let k = 0; k < rows; k++) {
    const bw = band * 1.5;
    const br = [];
    const n = 24;
    for (let i = 0; i < n; i++) {
      const t = (i + 0.5) / n - 0.5;
      br.push({ off: t * bw + (r() - 0.5) * (bw / n), lag: r() * 0.1 + Math.abs(t) * 0.14, lw: (bw / n) * (1.3 + r() * 1.7), a: 0.5 + r() * 0.5, ph: r() * 6.28, st: r() * 0.05 });
    }
    strokes.push({ dir: k % 2 ? -1 : 1, yc: (k + 0.5) * band, tilt: (r() - 0.5) * band * 0.4, bw, br });
  }
  let last = -1;
  const draw = (p) => {
    p = clamp(p);
    if (Math.abs(p - last) < 0.0004) return;
    last = p;
    ctx.globalCompositeOperation = 'source-over';
    ctx.globalAlpha = 1;
    ctx.clearRect(0, 0, W, H);
    if (p >= 1) return;
    ctx.drawImage(under, 0, 0, W, H);
    if (p <= 0) return;
    ctx.globalCompositeOperation = 'destination-out';
    ctx.lineCap = 'round';
    const f = p * rows;
    for (let k = 0; k < rows; k++) {
      const s = clamp(f - k);
      if (s <= 0) break;
      const S = strokes[k];
      const head = s * 1.25;
      const x0 = S.dir > 0 ? -0.05 * W : 1.05 * W;
      const span = 1.1 * W * S.dir;
      const core = Math.min(1, head - 0.22);
      if (core > 0) {
        const hh = S.bw * 0.36;
        const ya = S.yc - S.tilt * 0.5, yb = S.yc + S.tilt * (core - 0.5);
        ctx.globalAlpha = 1;
        ctx.beginPath();
        ctx.moveTo(x0, ya - hh);
        ctx.lineTo(x0 + span * core, yb - hh);
        ctx.lineTo(x0 + span * core, yb + hh);
        ctx.lineTo(x0, ya + hh);
        ctx.closePath();
        ctx.fill();
      }
      for (const b of S.br) {
        const u = Math.min(1, head - b.lag);
        if (u <= b.st) continue;
        ctx.globalAlpha = b.a;
        ctx.lineWidth = b.lw;
        ctx.beginPath();
        for (let j = 0; j <= 12; j++) {
          const v = b.st + ((u - b.st) * j) / 12;
          const x = x0 + span * v;
          const y = S.yc + S.tilt * (v - 0.5) + b.off + Math.sin(b.ph + v * 7) * S.bw * 0.03;
          if (j) ctx.lineTo(x, y); else ctx.moveTo(x, y);
        }
        ctx.stroke();
      }
    }
  };
  return { draw };
};

const decoded = (img) => (img.complete && img.naturalWidth ? (img.decode ? img.decode().catch(() => {}) : Promise.resolve()) : new Promise((ok) => { img.addEventListener('load', () => ok(), { once: true }); img.addEventListener('error', () => ok(), { once: true }); }));

const hero = d.querySelector('.hero');
if (hero) {
  const screen = hero.querySelector('.screen');
  const canvas = screen.querySelector('canvas');
  const under = screen.querySelector('.under');
  const fin = screen.querySelector('.fin');
  const phone = hero.querySelector('.phone');
  const stage = hero.querySelector('.stage');
  const wide = matchMedia('(min-width: 981px)');
  const pinned = () => wide.matches;
  let paint = null, intro = 0, visible = true, raf = 0;
  const cur = { turn: -16, rx: 0, ry: 0 }, tgt = { turn: -16, rx: 0, ry: 0 };
  const scrollP = () => {
    if (pinned()) {
      const r = hero.getBoundingClientRect();
      return clamp((-r.top / (hero.offsetHeight - innerHeight)) * 1.12);
    }
    const r = screen.getBoundingClientRect();
    return clamp((innerHeight * 0.75 - r.top) / (r.height * 0.9));
  };
  const frame = () => {
    raf = 0;
    const p = reduce ? 0.55 : Math.max(intro, scrollP());
    if (paint) paint.draw(p);
    hero.style.setProperty('--p', p.toFixed(3));
    stage.classList.toggle('done', p > 0.97);
    hero.classList.toggle('moved', p > 0.16);
    const base = pinned() ? -16 : -10;
    tgt.turn = reduce ? -6 : base * (1 - easeOut(p));
    let moving = false;
    for (const k of ['turn', 'rx', 'ry']) {
      const dv = tgt[k] - cur[k];
      cur[k] = Math.abs(dv) < 0.02 ? tgt[k] : cur[k] + dv * 0.12;
      if (cur[k] !== tgt[k]) moving = true;
    }
    phone.style.setProperty('--turn', `${cur.turn.toFixed(2)}deg`);
    phone.style.setProperty('--rx', `${cur.rx.toFixed(2)}deg`);
    phone.style.setProperty('--ry', `${cur.ry.toFixed(2)}deg`);
    if (moving && visible) raf = requestAnimationFrame(frame);
  };
  const kick = () => { if (!raf && visible) raf = requestAnimationFrame(frame); };
  phone.classList.add('live');
  onScrollFns.add(kick);
  inView(hero, (v) => { visible = v; if (v) kick(); });
  d.addEventListener('visibilitychange', () => { visible = !d.hidden; if (visible) kick(); });
  if (finePointer && !reduce) {
    const pin = hero.querySelector('.hero-pin');
    pin.addEventListener('pointermove', (e) => {
      const r = phone.getBoundingClientRect();
      const dx = clamp((e.clientX - (r.left + r.width / 2)) / innerWidth, -0.5, 0.5);
      const dy = clamp((e.clientY - (r.top + r.height / 2)) / innerHeight, -0.5, 0.5);
      tgt.ry = dx * 10;
      tgt.rx = -dy * 7;
      kick();
    });
    pin.addEventListener('pointerleave', () => { tgt.rx = 0; tgt.ry = 0; kick(); });
  }
  if (canvas.getContext) {
    Promise.all([decoded(under), decoded(fin)]).then(() => {
      if (!under.naturalWidth || !fin.naturalWidth) return;
      paint = painter(canvas, under, 7, pinned() ? 9 : 8);
      paint.draw(0.0001);
      screen.classList.add('ready');
      kick();
      if (reduce) return;
      const t0 = performance.now() + 350;
      const step = (t) => {
        intro = 0.125 * easeOut(clamp((t - t0) / 1600));
        frame();
        if (t - t0 < 1600) requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    });
  }
}

const cards = [...d.querySelectorAll('[data-under]')];
if (cards.length && !reduce) {
  const ready = new WeakMap();
  once(cards, (fig) => {
    const frameEl = fig.querySelector('.frame') || fig;
    const img = new Image();
    img.decoding = 'async';
    img.src = fig.dataset.under;
    img.decode().then(() => {
      if (fig.dataset.played) return;
      const cv = d.createElement('canvas');
      cv.setAttribute('aria-hidden', 'true');
      const rows = Math.max(4, Math.min(9, Math.round((img.naturalHeight / img.naturalWidth) * 4.2)));
      const p = painter(cv, img, Number(fig.dataset.seed || 3), rows);
      p.draw(0.0001);
      frameEl.appendChild(cv);
      ready.set(fig, { cv, p });
    }).catch(() => {});
  }, { margin: '700px 0px 700px 0px' });
  once(cards, (fig) => {
    const go = () => {
      const st = ready.get(fig);
      fig.dataset.played = '1';
      if (!st) return;
      const t0 = performance.now() + Number(fig.dataset.delay || 0);
      const dur = 2100;
      const step = (t) => {
        const k = clamp((t - t0) / dur);
        st.p.draw(ease(k));
        if (k < 1) requestAnimationFrame(step);
        else st.cv.remove();
      };
      requestAnimationFrame(step);
    };
    if (ready.get(fig)) go(); else setTimeout(go, 250);
  }, { margin: '0px 0px -28% 0px' });
}

const windows = [...d.querySelectorAll('.window')];
if (windows.length && !reduce) {
  const upd = () => {
    for (const w of windows) {
      const r = w.getBoundingClientRect();
      if (r.bottom < -100 || r.top > innerHeight + 100) continue;
      w.style.setProperty('--tilt', clamp((r.top - innerHeight * 0.18) / (innerHeight * 0.62)).toFixed(3));
    }
  };
  onScrollFns.add(upd);
  upd();
}

const pars = [...d.querySelectorAll('.bench-pic')];
if (pars.length && !reduce && innerWidth > 980) {
  const upd = () => {
    for (const el of pars) {
      const r = el.parentElement.getBoundingClientRect();
      if (r.bottom < -100 || r.top > innerHeight + 100) continue;
      el.style.setProperty('--par', ((innerHeight / 2 - (r.top + r.height / 2)) * 0.08).toFixed(1));
    }
  };
  onScrollFns.add(upd);
  upd();
}

const steps = [...d.querySelectorAll('.step')];
if (steps.length) {
  const layers = [...d.querySelectorAll('.layer')];
  const set = (i) => {
    steps.forEach((s, k) => s.classList.toggle('on', k === i));
    layers.forEach((l, k) => l.classList.toggle('on', k === i));
  };
  set(0);
  if ('IntersectionObserver' in window) {
    const io = new IntersectionObserver((es) => {
      for (const e of es) if (e.isIntersecting) set(steps.indexOf(e.target));
    }, { rootMargin: innerWidth > 980 ? '-45% 0px -45% 0px' : '-62% 0px -30% 0px' });
    steps.forEach((s) => io.observe(s));
  }
}

for (const v of d.querySelectorAll('video[data-src]')) {
  let loaded = false;
  if (reduce) v.controls = true;
  inView(v, (near) => {
    if (near && !loaded) { loaded = true; v.src = v.dataset.src; }
  }, '400px 0px');
  inView(v, (vis) => {
    if (reduce) return;
    if (vis && loaded) v.play().catch(() => {});
    else v.pause();
  }, '-15% 0px');
}

for (const b of d.querySelectorAll('.copy-btn')) {
  b.addEventListener('click', async () => {
    const pre = b.parentElement.querySelector('pre');
    try {
      await navigator.clipboard.writeText(pre.innerText.trim());
      b.textContent = 'Copied';
    } catch {
      b.textContent = 'Select and copy';
    }
    setTimeout(() => { b.textContent = 'Copy'; }, 1600);
  });
}

runScroll();
