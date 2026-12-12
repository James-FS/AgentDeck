import { join } from 'node:path';
import { createApp, defaultDataDir, issueBootstrapTicket, startLocalServer } from '../../server/src/app.ts';

const { parentPort } = process;
const [staticDir, smokeDirectory] = process.argv.slice(2);

let app;
try {
  const dataDir = defaultDataDir();
  app = createApp({
    port: 0,
    staticDir,
    dataDir,
    demoDir: join(dataDir, 'demo'),
    ...(smokeDirectory ? {
      homeDir: join(smokeDirectory, 'home'),
      discoveryEnv: {},
    } : {}),
  });
  const url = await startLocalServer(app, 0, { logUrl: false });
  parentPort.on('message', async ({ data }) => {
    if (data === 'ticket') {
      parentPort.postMessage({ ticket: issueBootstrapTicket(app) });
      return;
    }
    if (data !== 'shutdown') return;
    try {
      await app.close();
      process.exit(0);
    } catch (error) {
      console.error(error);
      process.exit(1);
    }
  });
  parentPort.postMessage({ url });
} catch (error) {
  parentPort.postMessage({ error: error.message });
  await app?.close().catch(() => undefined);
  process.exitCode = 1;
}
