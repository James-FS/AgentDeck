declare module '*.vue' {
  import type { DefineComponent } from 'vue';

  const component: DefineComponent<Record<string, never>, Record<string, never>, unknown>;
  export default component;
}

interface Window {
  agentDeckDesktop?: {
    reconnect(): Promise<string | null>;
    onServiceExited(callback: () => void): () => void;
    getTheme(): Promise<'system' | 'light' | 'dark'>;
    setTheme(mode: 'system' | 'light' | 'dark'): Promise<void>;
  };
}
