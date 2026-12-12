import { ref } from 'vue';

export type ThemeMode = 'system' | 'light' | 'dark';

const themeKey = 'agentdeck:theme';
const systemTheme = window.matchMedia('(prefers-color-scheme: dark)');
export const themeMode = ref<ThemeMode>('system');

function applyTheme() {
  const dark = themeMode.value === 'dark' || (themeMode.value === 'system' && systemTheme.matches);
  document.documentElement.classList.toggle('dark', dark);
}

export async function initializeAppearance() {
  try {
    const saved = window.agentDeckDesktop
      ? await window.agentDeckDesktop.getTheme()
      : localStorage.getItem(themeKey);
    if (saved === 'light' || saved === 'dark') themeMode.value = saved;
  } catch {
    // The system theme still works when preferences cannot be read.
  }
  applyTheme();
  systemTheme.addEventListener('change', applyTheme);
}

export async function selectTheme(mode: ThemeMode) {
  if (mode === themeMode.value) return;
  try {
    if (window.agentDeckDesktop) await window.agentDeckDesktop.setTheme(mode);
    else localStorage.setItem(themeKey, mode);
  } catch {
    // Keep the selected appearance for this window when storage is unavailable.
  }
  themeMode.value = mode;
  applyTheme();
}
