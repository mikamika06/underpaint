export function evalExpr(input: string, current: number | null): number | null {
  let s = input.trim().replace(/,/g, '.').replace(/[×x]/g, '*').replace(/÷/g, '/');
  if (!s) return null;
  if (current != null && /^[*/+]/.test(s)) s = `${current}${s}`;
  if (current != null && /^-\s/.test(s)) s = `${current}${s}`;
  s = s.replace(/(\d+(?:\.\d+)?)\s*%/g, (_, n) => (current != null ? `(${current}*${n}/100)` : `(${n})`));
  let i = 0;
  const peek = () => s[i];
  const ws = () => {
    while (s[i] === ' ') i++;
  };
  const num = (): number => {
    ws();
    if (peek() === '(') {
      i++;
      const v = add();
      ws();
      if (peek() !== ')') throw new Error('paren');
      i++;
      return v;
    }
    if (peek() === '-') {
      i++;
      return -num();
    }
    if (peek() === '+') {
      i++;
      return num();
    }
    const m = /^\d*\.?\d+(?:e[+-]?\d+)?/i.exec(s.slice(i));
    if (!m) throw new Error('num');
    i += m[0].length;
    return parseFloat(m[0]);
  };
  const mul = (): number => {
    let v = num();
    for (;;) {
      ws();
      const c = peek();
      if (c === '*') { i++; v *= num(); }
      else if (c === '/') { i++; const d = num(); v = d === 0 ? NaN : v / d; }
      else return v;
    }
  };
  const add = (): number => {
    let v = mul();
    for (;;) {
      ws();
      const c = peek();
      if (c === '+') { i++; v += mul(); }
      else if (c === '-') { i++; v -= mul(); }
      else return v;
    }
  };
  try {
    const v = add();
    ws();
    if (i !== s.length || !Number.isFinite(v)) return null;
    return v;
  } catch {
    return null;
  }
}

export function roundTo(v: number, precision: number): number {
  const f = Math.pow(10, precision);
  return Math.round(v * f) / f;
}

export function formatNum(v: number, precision = 2): string {
  const r = roundTo(v, precision);
  return Object.is(r, -0) ? '0' : String(r);
}
