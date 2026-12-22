export type Lang = 'up' | 'html' | 'css' | 'tsx' | 'swift' | 'text';

export interface Tok {
  t: 'key' | 'str' | 'num' | 'tag' | 'attr' | 'com' | 'punct' | 'plain';
  v: string;
}

const KW: Record<string, Set<string>> = {
  tsx: new Set('import export from default function return const let var if else for while new class extends interface type as typeof null undefined true false this async await of in'.split(' ')),
  swift: new Set('import struct var let func return some View body if else for in true false nil private public static self case enum extension init guard'.split(' ')),
  css: new Set([]),
  up: new Set('page screen frame row col stack grid free rect ellipse line polygon star path text span image icon chart divider spacer slot component when tokens styles use'.split(' ')),
};

function lexGeneric(src: string, lang: Lang): Tok[] {
  const out: Tok[] = [];
  const kw = KW[lang] ?? new Set<string>();
  const re =
    lang === 'up'
      ? /(\/\/[^\n]*)|("(?:[^"\\\n]|\\.)*")|(\$[\w.]+)|(#[0-9A-Fa-f]{3,8}\b)|(-?\b\d+(?:\.\d+)?%?)|([A-Za-z_][\w.-]*)(?==)|([A-Za-z_][\w-]*)|(\s+)|([^\sA-Za-z_"$#\d]+)/g
      : lang === 'css'
        ? /(\/\*[\s\S]*?\*\/)|("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')|(#[0-9A-Fa-f]{3,8}\b)|(-?\b\d+(?:\.\d+)?(?:px|%|rem|em|s|ms|deg|fr)?)|([a-z-]+)(?=\s*:)|([.#]?[A-Za-z_][\w-]*)|(\s+)|([^\sA-Za-z_"'#\d]+)/g
        : /(\/\/[^\n]*|\/\*[\s\S]*?\*\/)|("(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|`(?:[^`\\]|\\.)*`)|(#[0-9A-Fa-f]{6,8}\b)|(-?\b\d+(?:\.\d+)?\b)|([A-Za-z_$][\w$]*)(?=\s*[:=](?!=))|([A-Za-z_$][\w$]*)|(\s+)|([^\sA-Za-z_$"'`\d]+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(src))) {
    if (m[1]) out.push({ t: 'com', v: m[1] });
    else if (m[2]) out.push({ t: 'str', v: m[2] });
    else if (m[3]) out.push({ t: lang === 'up' ? 'attr' : 'num', v: m[3] });
    else if (m[4]) out.push({ t: 'num', v: m[4] });
    else if (m[5]) out.push({ t: lang === 'up' ? 'attr' : 'num', v: m[5] });
    else if (m[6]) out.push({ t: lang === 'up' ? 'attr' : lang === 'css' ? 'attr' : 'attr', v: m[6] });
    else if (m[7]) {
      const w = m[7];
      if (kw.has(w)) out.push({ t: 'key', v: w });
      else if (lang === 'up' && /^[A-Z]/.test(w)) out.push({ t: 'tag', v: w });
      else if ((lang === 'tsx' || lang === 'swift') && /^[A-Z]/.test(w)) out.push({ t: 'tag', v: w });
      else if (lang === 'css' && /^[.#]/.test(w)) out.push({ t: 'tag', v: w });
      else out.push({ t: 'plain', v: w });
    } else if (m[8]) out.push({ t: 'plain', v: m[8] });
    else if (m[9]) out.push({ t: 'punct', v: m[9] });
  }
  if (lang === 'up') {
    for (let i = 0; i < out.length; i++) {
      const tk = out[i];
      if (tk.t === 'num' && tk.v.startsWith('#')) continue;
      if (tk.t === 'attr' && /^\$/.test(tk.v)) tk.t = 'num';
    }
  }
  return out;
}

function lexHtml(src: string): Tok[] {
  const out: Tok[] = [];
  const re = /(<!--[\s\S]*?-->)|(<\/?)([A-Za-z][\w-]*)|(\/?>)|([A-Za-z_:][\w:.-]*)(=)("[^"]*"|'[^']*')|(<style[^>]*>)([\s\S]*?)(?=<\/style>)|([^<]+)|(<)/g;
  let m: RegExpExecArray | null;
  let inTag = false;
  while ((m = re.exec(src))) {
    if (m[1]) out.push({ t: 'com', v: m[1] });
    else if (m[2]) {
      out.push({ t: 'punct', v: m[2] }, { t: 'tag', v: m[3] });
      inTag = true;
    } else if (m[4]) {
      out.push({ t: 'punct', v: m[4] });
      inTag = false;
    } else if (m[5]) out.push({ t: 'attr', v: m[5] }, { t: 'punct', v: m[6] }, { t: 'str', v: m[7] });
    else if (m[10]) {
      if (inTag) {
        for (const part of m[10].split(/(\s+)/)) if (part) out.push({ t: /\s/.test(part) ? 'plain' : 'attr', v: part });
      } else out.push({ t: 'plain', v: m[10] });
    } else if (m[11]) out.push({ t: 'punct', v: m[11] });
  }
  const fixed: Tok[] = [];
  for (let i = 0; i < out.length; i++) {
    const tk = out[i];
    fixed.push(tk);
    if (tk.t === 'tag' && tk.v === 'style') {
      const close = out.findIndex((x, j) => j > i && x.t === 'punct' && x.v.endsWith('>'));
      if (close > 0) {
        for (let j = i + 1; j <= close; j++) fixed.push(out[j]);
        const next = out[close + 1];
        if (next && next.t === 'plain') {
          fixed.push(...lexGeneric(next.v, 'css'));
          i = close + 1;
        } else i = close;
      }
    }
  }
  return fixed;
}

export function lex(src: string, lang: Lang): Tok[] {
  if (lang === 'text') return [{ t: 'plain', v: src }];
  if (lang === 'html') return lexHtml(src);
  return lexGeneric(src, lang);
}

export function langOf(path: string): Lang {
  if (path.endsWith('.up')) return 'up';
  if (/\.html?$/.test(path)) return 'html';
  if (path.endsWith('.css')) return 'css';
  if (/\.(t|j)sx?$/.test(path)) return 'tsx';
  if (path.endsWith('.swift')) return 'swift';
  return 'text';
}

export function lines(toks: Tok[]): Tok[][] {
  const out: Tok[][] = [[]];
  for (const tk of toks) {
    const parts = tk.v.split('\n');
    parts.forEach((p, i) => {
      if (i > 0) out.push([]);
      if (p) out[out.length - 1].push({ t: tk.t, v: p });
    });
  }
  return out;
}
