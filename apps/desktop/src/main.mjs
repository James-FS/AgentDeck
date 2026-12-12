import { app, BrowserWindow, dialog, ipcMain, nativeTheme, screen, shell, utilityProcess } from 'electron';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, writeFileSync } from 'node:fs';
import { basename, dirname, isAbsolute, join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { checkWindow } from './smoke.mjs';
import { isThemeMode, readAppearance, windowOptions, writeAppearance } from './appearance.mjs';

const smokeMode = process.argv.includes('--agentdeck-packaging-smoke');
const smokeDirectory = smokeMode ? process.env.AGENTDECK_DESKTOP_SMOKE_DIR ?? '' : '';
const webDirectory = join(process.resourcesPath, 'web');
let window;
let origin;
let service;
let reconnecting;
let quitting = false;
let exitCode = 0;
let smokeResult = { error: '桌面验收提前结束。' };
let appearanceFile;
let appearance;

async function serviceReply(child, timeout, command) {
  const abort = new AbortController();
  const options = { signal: abort.signal, ref: false };
  const outcome = Promise.race([
    once(child, 'message', options).then(([message]) => message),
    once(child, 'exit', options).then(([code]) => ({ error: `本机服务已退出，退出码 ${code}。` })),
    delay(timeout, { error: '等待本机服务响应超时。' }, options),
  ]);
  try {
    if (command) child.postMessage(command);
    const response = await outcome;
    if (response.error) throw new Error(response.error);
    return response;
  } finally {
    abort.abort();
  }
}

async function startService() {
  const args = [webDirectory];
  if (smokeMode) args.push(smokeDirectory);
  const child = utilityProcess.fork(join(import.meta.dirname, 'service.mjs'), args, {
    serviceName: 'AgentDeck local service',
    env: {
      ...process.env,
      NODE_ENV: 'production',
      ...(smokeMode ? { AGENTDECK_HOME: join(smokeDirectory, 'data') } : {}),
    },
  });
  const exited = new Promise(resolve => child.once('exit', resolve));
  const current = { child, ready: false, exited, stopping: undefined };
  service = current;
  child.on('error', () => console.error('本机服务进程异常。'));
  child.once('exit', () => {
    if (service !== current) return;
    service = undefined;
    if (current.ready && !current.stopping && !quitting && window && !window.isDestroyed()) {
      window.webContents.send('agentdeck:service-exited');
    }
  });
  const { url } = await serviceReply(child, 20_000);
  current.ready = true;
  return url;
}

function stopService() {
  const current = service;
  if (!current) return Promise.resolve();
  current.stopping ??= Promise.resolve().then(async () => {
    if (!current.ready) current.child.kill();
    else current.child.postMessage('shutdown');
    const code = await Promise.race([current.exited, delay(8_000, null, { ref: false })]);
    if (code === null) {
      current.child.kill();
      await Promise.race([current.exited, delay(3_000, null, { ref: false })]);
      throw new Error('本机服务关闭超时。');
    }
    if (current.ready && code !== 0) throw new Error(`本机服务关闭失败，退出码 ${code}。`);
  });
  return current.stopping;
}

async function loadService() {
  if (service) await stopService();
  const previousOrigin = origin;
  try {
    const url = await startService();
    if (quitting) return;
    origin = new URL(url).origin;
    await window.loadURL(url).catch(() => { throw new Error('无法加载 AgentDeck 界面。'); });
  } catch (error) {
    origin = previousOrigin;
    await stopService();
    throw error;
  }
}

function isTrustedFrame(event) {
  const contents = window?.webContents;
  const frame = event.senderFrame;
  return !quitting && origin && contents && event.sender === contents && frame && frame === contents.mainFrame
    && URL.canParse(frame.url) && new URL(frame.url).origin === origin;
}

function reconnect(event) {
  if (!isTrustedFrame(event)) throw new Error('当前窗口无权连接本机服务。');
  reconnecting ??= (async () => {
    if (service?.ready) {
      const { ticket } = await serviceReply(service.child, 5_000, 'ticket');
      return ticket;
    }
    await loadService();
    return null;
  })().finally(() => { reconnecting = undefined; });
  return reconnecting;
}

function saveWindowAppearance() {
  if (!window || window.isDestroyed()) return;
  appearance.bounds = window.getNormalBounds();
  appearance.maximized = window.isMaximized();
  writeAppearance(appearanceFile, appearance);
}

function createWindow(openExternal) {
  const mainWindow = new BrowserWindow({
    ...windowOptions(screen, appearance.bounds),
    title: 'AgentDeck',
    icon: join(webDirectory, 'favicon.ico'),
    show: false,
    backgroundColor: nativeTheme.shouldUseDarkColors ? '#161D1B' : '#F2F4F4',
    webPreferences: {
      preload: join(import.meta.dirname, 'preload.cjs'),
      partition: 'agentdeck-desktop',
      nodeIntegration: false,
      contextIsolation: true,
      sandbox: true,
    },
  });
  const contents = mainWindow.webContents;
  contents.setWindowOpenHandler(({ url }) => {
    if (origin && URL.canParse(contents.getURL()) && new URL(contents.getURL()).origin === origin && URL.canParse(url)) {
      const target = new URL(url);
      if (target.origin !== origin && !target.username && !target.password
        && ['https:', 'http:', 'mailto:'].includes(target.protocol)) {
        void openExternal(target.href).catch(error => console.error('打开系统链接失败。', error.message));
      }
    }
    return { action: 'deny' };
  });
  for (const eventName of ['will-frame-navigate', 'will-redirect']) {
    contents.on(eventName, event => {
      if (!URL.canParse(event.url) || new URL(event.url).origin !== origin) event.preventDefault();
    });
  }
  mainWindow.on('close', saveWindowAppearance);
  mainWindow.once('closed', () => { window = undefined; });
  return mainWindow;
}

async function openWindow() {
  const externalLinks = [];
  appearanceFile = join(app.getPath('userData'), 'desktop-appearance.json');
  appearance = readAppearance(appearanceFile);
  nativeTheme.themeSource = appearance.theme;
  window = createWindow(smokeMode ? async url => { externalLinks.push(url); } : url => shell.openExternal(url));
  while (!quitting) {
    try {
      await loadService();
      break;
    } catch (error) {
      if (quitting) return;
      if (smokeMode) throw error;
      const { response } = await dialog.showMessageBox({
        type: 'error', title: 'AgentDeck', message: '无法启动 AgentDeck 本机服务。',
        detail: error.message, buttons: ['重试', '退出'], defaultId: 0, cancelId: 1,
      });
      if (response !== 0) { app.quit(); return; }
    }
  }
  if (quitting) return;
  if (!smokeMode) {
    window.show();
    if (appearance.maximized) window.maximize();
    return;
  }

  const layout = await checkWindow(window, {
    app, smokeDirectory, externalLinks,
    expectExistingData: process.argv.includes('--agentdeck-smoke-existing-data'),
    getServicePid: () => service?.child.pid,
    crashService: () => service.child.kill(),
  });
  smokeResult = { electron: process.versions.electron, modules: process.versions.modules, arch: process.arch, origin, ...layout };
  app.quit();
}

function reportFailure(error) {
  exitCode = 1;
  if (smokeMode) smokeResult = { error: error.message };
  else console.error(error.message);
}

function handleInstallerEvent() {
  const event = process.argv[1];
  if (event === '--squirrel-obsolete') { app.exit(0); return true; }
  const shortcuts = {
    '--squirrel-install': '--createShortcut',
    '--squirrel-updated': '--createShortcut',
    '--squirrel-uninstall': '--removeShortcut',
  };
  if (!Object.hasOwn(shortcuts, event)) return false;

  const update = join(dirname(process.execPath), '..', 'Update.exe');
  const helper = spawn(update, [`${shortcuts[event]}=${basename(process.execPath)}`], {
    windowsHide: true, stdio: 'ignore',
  });
  helper.once('error', () => app.exit(1));
  helper.once('exit', code => app.exit(code === 0 ? 0 : 1));
  return true;
}

function run() {
  if (handleInstallerEvent()) return;
  app.setAppUserModelId('com.squirrel.AgentDeckDesktop.AgentDeck');

  if (smokeMode) {
    if (!app.isPackaged || !isAbsolute(smokeDirectory)) { app.exit(1); return; }
    const profile = join(smokeDirectory, 'profile');
    mkdirSync(profile, { recursive: true });
    app.setPath('userData', profile);
  }
  if (!app.requestSingleInstanceLock()) { app.exit(0); return; }
  if (smokeMode && process.argv.includes('--agentdeck-smoke-secondary')) { app.exit(2); return; }
  app.on('second-instance', () => {
    if (quitting || !window || window.isDestroyed()) return;
    if (window.isMinimized()) window.restore();
    if (window.isVisible()) window.focus();
  });
  app.on('window-all-closed', () => app.quit());
  app.on('before-quit', event => {
    event.preventDefault();
    if (quitting) return;
    saveWindowAppearance();
    quitting = true;
    void stopService().catch(reportFailure).finally(() => {
      if (smokeMode) writeFileSync(join(smokeDirectory, 'result.json'), JSON.stringify(smokeResult));
      app.exit(exitCode);
    });
  });
  ipcMain.handle('agentdeck:reconnect', reconnect);
  ipcMain.handle('agentdeck:get-theme', event => {
    if (!isTrustedFrame(event)) throw new Error('当前窗口无权读取外观设置。');
    return appearance.theme;
  });
  ipcMain.handle('agentdeck:set-theme', (event, mode) => {
    if (!isTrustedFrame(event) || !isThemeMode(mode)) throw new Error('外观设置无效。');
    appearance.theme = mode;
    nativeTheme.themeSource = mode;
    writeAppearance(appearanceFile, appearance);
  });
  void app.whenReady().then(openWindow).catch(error => {
    reportFailure(error);
    app.quit();
  });
}

run();
