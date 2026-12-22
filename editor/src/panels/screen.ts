import { signal } from '@preact/signals';

function width(): number {
  return typeof window === 'undefined' ? 1440 : window.innerWidth;
}

export const screenW = signal(width());
export const isPhone = signal(width() < 768);
export const isNarrow = signal(width() < 1024);

if (typeof window !== 'undefined') {
  window.addEventListener('resize', () => {
    const w = width();
    screenW.value = w;
    isPhone.value = w < 768;
    isNarrow.value = w < 1024;
  });
}
