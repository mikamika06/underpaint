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
  const sep = /[\s/_\-.#:]/;
  const isBoundary = (i: number) => i === 0 || sep.test(t[i - 1]) || (text[i] !== t[i] && text[i - 1] === t[i - 1]);
  const chars = [...q].filter((c) => c !== ' ');
  let best: FuzzyHit | null = null;
  for (let start = t.indexOf(chars[0]); start >= 0; start = t.indexOf(chars[0], start + 1)) {
    if (start > 0 && !isBoundary(start)) continue;
    const hit = scan(t, chars, start, sep, isBoundary);
    if (hit && (!best || hit.score > best.score)) best = hit;
  }
  return best ? { score: best.score - t.length * 0.3, marks: best.marks } : null;
}

function scan(t: string, chars: string[], start: number, sep: RegExp, isBoundary: (i: number) => boolean): FuzzyHit | null {
  const marks = [start];
  let score = 9;
  let prev = start;
  for (const ch of chars.slice(1)) {
    let found = -1;
    for (let i = prev + 1; i < t.length; i++) {
      if (t[i] !== ch) continue;
      if (i === prev + 1 || isBoundary(i) || !sep.test(t.slice(prev + 1, i))) {
        found = i;
        break;
      }
    }
    if (found < 0) return null;
    score += found === prev + 1 ? 12 : isBoundary(found) ? 9 : 1;
    marks.push(found);
    prev = found;
  }
  return { score, marks };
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
