import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

function parseBlockVars(css: string, selector: string): Record<string, string> {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const re = new RegExp(`${escaped}\\s*\\{([\\s\\S]*?)\\}`);
  const match = css.match(re);
  if (!match) {
    throw new Error(`Không tìm thấy selector ${selector}`);
  }
  const vars: Record<string, string> = {};
  for (const line of match[1].split('\n')) {
    const m = line.match(/^\s*(--[a-z0-9-]+)\s*:\s*([^;]+);/);
    if (m) {
      vars[m[1]] = m[2].trim();
    }
  }
  return vars;
}

function parseColor(value: string, bg: [number, number, number]): [number, number, number] {
  if (value.startsWith('#')) {
    const hex = value.slice(1);
    const r = Number.parseInt(hex.slice(0, 2), 16);
    const g = Number.parseInt(hex.slice(2, 4), 16);
    const b = Number.parseInt(hex.slice(4, 6), 16);
    return [r, g, b];
  }
  const rgba = value.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([0-9.]+))?\)/);
  if (!rgba) {
    throw new Error(`Không đọc được màu: ${value}`);
  }
  const r = Number(rgba[1]);
  const g = Number(rgba[2]);
  const b = Number(rgba[3]);
  const a = rgba[4] !== undefined ? Number(rgba[4]) : 1;
  return [
    Math.round(r * a + bg[0] * (1 - a)),
    Math.round(g * a + bg[1] * (1 - a)),
    Math.round(b * a + bg[2] * (1 - a)),
  ];
}

function luminance([r, g, b]: [number, number, number]): number {
  const chan = [r, g, b].map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * chan[0] + 0.7152 * chan[1] + 0.0722 * chan[2];
}

function contrastRatio(c1: [number, number, number], c2: [number, number, number]): number {
  const l1 = luminance(c1);
  const l2 = luminance(c2);
  const hi = Math.max(l1, l2);
  const lo = Math.min(l1, l2);
  return (hi + 0.05) / (lo + 0.05);
}

describe('Theme WCAG contrast checks', () => {
  it('switch tracks and control borders meet 3:1 contrast against surface across all OS and themes', () => {
    for (const os of ['macos', 'windows', 'ubuntu'] as const) {
      const cssPath = path.resolve(process.cwd(), 'src', 'theme', `${os}.css`);
      const css = fs.readFileSync(cssPath, 'utf8');
      for (const selector of [`[data-os="${os}"]`, `[data-os="${os}"][data-theme="dark"]`]) {
        const vars = parseBlockVars(css, selector);
        const surface = parseColor(vars['--bg-surface'], [0, 0, 0]);
        const switchOff = parseColor(vars['--switch-off'], surface);
        const switchOn = parseColor(vars['--switch-on'], surface);
        const controlBorder = vars['--border-control']
          ? parseColor(vars['--border-control'], surface)
          : parseColor(vars['--border-subtle'], surface);

        expect(
          contrastRatio(switchOff, surface),
          `${selector} --switch-off contrast`,
        ).toBeGreaterThanOrEqual(3);
        expect(
          contrastRatio(switchOn, surface),
          `${selector} --switch-on contrast`,
        ).toBeGreaterThanOrEqual(3);
        expect(
          contrastRatio(controlBorder, surface),
          `${selector} --border-control contrast`,
        ).toBeGreaterThanOrEqual(3);
      }
    }
  });
});
