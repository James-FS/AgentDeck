import { strict as assert } from 'node:assert';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { setTimeout as delay } from 'node:timers/promises';

const resourceLibrary = '[data-testid="scan-clients"]';
const reconnectButton = '.connect-page button';

async function runInWindow(window, fn, ...args) {
  return window.webContents.executeJavaScript(`(${fn.toString()})(...${JSON.stringify(args)})`);
}

async function waitFor(window, selector) {
  const deadline = Date.now() + 10_000;
  while (Date.now() < deadline) {
    if (await runInWindow(window, value => Boolean(document.querySelector(value)), selector).catch(() => false)) return;
    await delay(100);
  }
  throw new Error(`界面未出现预期元素 ${selector}。`);
}

async function verifyRenderer(expectExistingData) {
  if (location.hash.includes('ticket=')) throw new Error('启动票据仍保留在页面地址中。');

  async function request(route, options) {
    const response = await fetch(route, { ...options, signal: AbortSignal.timeout(5_000) });
    if (!response.ok) throw new Error(`${route} 返回 HTTP ${response.status}。`);
    return response.json();
  }

  const { csrfToken } = await request('/api/v1/session');
  const route = '/api/v1/resource-preferences';
  const preferences = await request(route);
  if (expectExistingData) {
    if (preferences.display.showBuiltin !== true) throw new Error('没有读到安装前保存的偏好。');
    return;
  }
  if (preferences.display.showBuiltin) throw new Error('验收数据目录已有资源偏好。');
  preferences.display.showBuiltin = true;
  await request(route, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrfToken },
    body: JSON.stringify(preferences),
  });
  const saved = await request(route);
  if (saved.display.showBuiltin !== true) throw new Error('未能从本机 API 读回已保存的偏好。');
}

async function readSession(window) {
  return runInWindow(window, async () => {
    const response = await fetch('/api/v1/session', { signal: AbortSignal.timeout(5000) });
    return { status: response.status, token: response.ok ? (await response.json()).csrfToken : null };
  });
}

async function click(window, selector) {
  await runInWindow(window, value => { document.querySelector(value).click(); }, selector);
}

export async function checkWindow(window, { app, smokeDirectory, externalLinks, expectExistingData, getServicePid, crashService }) {
  await waitFor(window, resourceLibrary);
  const initialBounds = window.getNormalBounds();
  const [minimumWidth, minimumHeight] = window.getMinimumSize();
  window.setSize(Math.max(minimumWidth, initialBounds.width - 32), Math.max(minimumHeight, initialBounds.height - 32));
  await runInWindow(window, verifyRenderer, expectExistingData);
  await runInWindow(window, () => window.agentDeckDesktop.setTheme('dark'));

  const signal = AbortSignal.timeout(10_000);
  const secondInstance = once(app, 'second-instance', { signal });
  const servicePid = getServicePid();
  const secondary = spawn(process.execPath, ['--agentdeck-packaging-smoke', '--agentdeck-smoke-secondary'], {
    cwd: smokeDirectory, stdio: 'ignore', windowsHide: true,
  });
  const [[secondaryCode]] = await Promise.all([once(secondary, 'exit', { signal }), secondInstance]);
  assert.equal(secondaryCode, 0, '重复启动进程没有交还给主实例。');
  assert.equal(getServicePid(), servicePid, '重复启动改变了本机后台。');
  assert.equal(window.constructor.getAllWindows().length, 1, '重复启动打开了另一个窗口。');

  await runInWindow(window, () => {
    window.open('https://example.test/skill');
    window.open('mailto:agentdeck@example.test');
    window.open('https://user:password@example.test/');
    window.open('file:///C:/agentdeck-smoke.txt');
  });
  assert.deepEqual(externalLinks, ['https://example.test/skill', 'mailto:agentdeck@example.test']);
  assert.equal(await runInWindow(window, () => location.protocol), 'http:');

  const initial = await readSession(window);
  const origin = new URL(window.webContents.getURL()).origin;
  await window.webContents.session.cookies.remove(origin, 'agentdeck_session');
  assert.equal((await readSession(window)).status, 401);
  await click(window, '[aria-label="刷新当前页面数据"]');
  await waitFor(window, reconnectButton);
  await click(window, reconnectButton);
  await waitFor(window, resourceLibrary);
  const renewed = await readSession(window);
  assert.equal(renewed.status, 200, '会话失效后未重新授权。');
  assert.notEqual(renewed.token, initial.token);
  assert.equal(getServicePid(), servicePid, '会话续签不应重启后台。');

  assert.equal(crashService(), true, '测试未能终止本机后台。');
  await waitFor(window, '.connect-error');
  const errorText = await runInWindow(window, () => document.querySelector('.connect-error').textContent);
  assert.match(errorText, /本机后台已退出/);
  await click(window, reconnectButton);
  await waitFor(window, resourceLibrary);
  const restarted = await readSession(window);
  assert.equal(restarted.status, 200, '后台退出后未重新建立会话。');
  assert.notEqual(restarted.token, renewed.token);
  assert.notEqual(getServicePid(), servicePid, '后台退出后未创建替代进程。');
  assert.equal(await runInWindow(window, () => document.documentElement.classList.contains('dark')), true,
    '更换后台端口后未恢复桌面主题。');
  assert.equal(await runInWindow(window, async () => {
    const response = await fetch('/api/v1/resource-preferences', { signal: AbortSignal.timeout(5000) });
    return response.ok && (await response.json()).display.showBuiltin;
  }), true, '重启后台后未能读回隔离数据库中的偏好。');
  return { initialBounds, windowBounds: window.getNormalBounds() };
}
