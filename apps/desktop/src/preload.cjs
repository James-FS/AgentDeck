/* Electron's sandboxed preload exposes its bridge through CommonJS. */
// eslint-disable-next-line @typescript-eslint/no-require-imports
const { contextBridge, ipcRenderer } = require('electron');

if (process.isMainFrame) {
  contextBridge.exposeInMainWorld('agentDeckDesktop', {
    reconnect: () => ipcRenderer.invoke('agentdeck:reconnect'),
    getTheme: () => ipcRenderer.invoke('agentdeck:get-theme'),
    setTheme: mode => ipcRenderer.invoke('agentdeck:set-theme', mode),
    onServiceExited(callback) {
      const listener = () => callback();
      ipcRenderer.on('agentdeck:service-exited', listener);
      return () => { ipcRenderer.removeListener('agentdeck:service-exited', listener); };
    },
  });
}
