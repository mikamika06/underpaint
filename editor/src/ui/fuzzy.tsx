import type { ComponentChildren } from 'preact';


export interface FuzzyHit {
  score: number;
  marks: number[];
}

export function fuzzy(query: string, text: string): FuzzyHit | null {
  const q = query.trim().toLowerCase();
  if (!q) return { score: 0, marks: [] };
  const t = text.toLowerCase();
  const direct = t.indexOf(q);
  if (direct >= 0) {
    const marks = Array.from({ length: q.length }, (_, i) => direct + i);
    const boundary = direct === 0 || /[\s/_\-.#]/.test(t[direct - 1]);
    return { score: 1000 - direct * 2 + (boundary ? 200 : 0) - t.length * 0.5, marks };
  }
  const marks: number[] = [];
  let score = 0;
  let ti = 0;
  let prev = -2;
  for (const ch of q) {
    if (ch === ' ') continue;
    let found = -1;
    while (ti < t.length) {
      if (t[ti] === ch) { found = ti; break; }
      ti++;
    }
    if (found < 0) return null;
    const boundary = found === 0 || /[\s/_\-.#]/.test(t[found - 1]);
    score += found === prev + 1 ? 12 : boundary ? 9 : 1;
    marks.push(found);
    prev = found;
    ti = found + 1;
  }
  return { score: score - t.length * 0.3, marks };
}

export function Highlight({ text, marks }: { text: string; marks: number[] }) {
  if (!marks.length) return <>{text}</>;
  const set = new Set(marks);
  const out: ComponentChildren[] = [];
  let buf = '';
  let on = false;
  const flush = () => {
    if (!buf) return;
    out.push(on ? <b class="up-hl">{buf}</b> : buf);
    buf = '';
  };
  for (let i = 0; i < text.length; i++) {
    const m = set.has(i);
    if (m !== on) {
      flush();
      on = m;
    }
    buf += text[i];
  }
  flush();
  return <>{out}</>;
}
