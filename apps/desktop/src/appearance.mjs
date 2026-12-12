import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

export function isThemeMode(mode) {
  return mode === 'system' || mode === 'light' || mode === 'dark';
}

export function readAppearance(file) {
  try {
    const saved = JSON.parse(readFileSync(file, 'utf8'));
    const bounds = saved.bounds;
    return {
      theme: isThemeMode(saved.theme) ? saved.theme : 'system',
      bounds: bounds && [bounds.x, bounds.y, bounds.width, bounds.height].every(Number.isSafeInteger)
        && bounds.width > 0 && bounds.height > 0 ? bounds : undefined,
      maximized: saved.maximized === true,
    };
  } catch {
    return { theme: 'system', bounds: undefined, maximized: false };
  }
}

export function writeAppearance(file, settings) {
  try {
    const pending = `${file}.tmp`;
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(pending, JSON.stringify(settings));
    renameSync(pending, file);
  } catch (error) {
    console.error('无法保存 AgentDeck 外观设置。', error.message);
  }
}

export function windowOptions(screen, saved) {
  const area = (saved ? screen.getDisplayMatching(saved) : screen.getPrimaryDisplay()).workArea;
  const minWidth = Math.min(760, area.width);
  const minHeight = Math.min(520, area.height);
  const width = Math.max(minWidth, Math.min(saved?.width ?? 1280, area.width));
  const height = Math.max(minHeight, Math.min(saved?.height ?? 850, area.height));
  const overlaps = saved && saved.x < area.x + area.width && saved.x + saved.width > area.x
    && saved.y < area.y + area.height && saved.y + saved.height > area.y;
  if (!overlaps) return { width, height, minWidth, minHeight };
  const x = Math.min(Math.max(saved.x, area.x), area.x + area.width - width);
  const y = Math.min(Math.max(saved.y, area.y), area.y + area.height - height);
  return { x, y, width, height, minWidth, minHeight };
}
