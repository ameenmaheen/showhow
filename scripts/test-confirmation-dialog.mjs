import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtemp, readFile } from 'node:fs/promises';
import { resolve, join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { createServer } from 'vite';

const server = await createServer({ configFile: false, esbuild: { jsx: 'automatic' },
  optimizeDeps: { noDiscovery: true, include: ['react', 'react-dom/client', 'react/jsx-dev-runtime'] },
  server: { host: '127.0.0.1', port: 0, watch: null, hmr: false } });
let edge;
let socket;
try {
  await server.listen();
  const url = server.resolvedUrls.local[0] + 'scripts/fixtures/confirmation-dialog.html';
  const profile = await mkdtemp(resolve('target/confirmation-edge-'));
  const edgePath = process.env.SHOWHOW_EDGE ?? 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
  let launchError;
  edge = spawn(edgePath, ['--headless=new', '--disable-gpu', '--no-first-run', '--disable-background-networking',
    '--remote-debugging-port=0', `--user-data-dir=${profile}`, url], { stdio: 'ignore', windowsHide: true });
  edge.on('error', (error) => { launchError = error; });
  let port;
  for (let attempt = 0; attempt < 100 && !port; attempt++) {
    if (launchError) throw launchError;
    const active = await readFile(join(profile, 'DevToolsActivePort'), 'utf8').catch(() => '');
    port = active.split('\n')[0];
    if (!port) await delay(100);
  }
  assert.ok(port, 'Edge DevTools did not start');
  const pages = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page = pages.find((item) => item.type === 'page' && item.url === url) ?? pages.find((item) => item.type === 'page');
  assert.ok(page);
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });
  let nextId = 0;
  const waiting = new Map();
  const browserErrors = [];
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.method === 'Runtime.exceptionThrown') browserErrors.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
    const done = waiting.get(message.id);
    if (done) { waiting.delete(message.id); done(message); }
  });
  async function send(method, params = {}) {
    const id = ++nextId;
    const reply = new Promise((resolve) => { waiting.set(id, resolve); });
    socket.send(JSON.stringify({ id, method, params }));
    const message = await reply;
    if (message.error) throw new Error(message.error.message);
    return message.result;
  }
  async function evaluate(expression) {
    const result = await send('Runtime.evaluate', { expression, returnByValue: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? expression);
    return result.result.value;
  }
  async function until(expression) {
    for (let attempt = 0; attempt < 80; attempt++) {
      if (await evaluate(expression)) return;
      await delay(50);
    }
    assert.fail(`${expression} at ${await evaluate('location.href')} · ${browserErrors.join(' | ')}`);
  }
  async function key(name, code, modifiers = 0) {
    const event = { key: name, code: name, windowsVirtualKeyCode: code, modifiers };
    await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...event });
    await send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
  }

  await send('Runtime.enable');
  await send('Page.navigate', { url });
  await until("Boolean(document.querySelector('#open'))");
  await evaluate("document.querySelector('#open').focus({ preventScroll: true }); scrollTo(0, 1000)");
  await until('scrollY > 900');
  await evaluate("document.querySelector('#open').click()");
  await until("document.querySelector('dialog')?.matches(':modal')");
  const geometry = await evaluate(`(() => {
    const rect = document.querySelector('dialog').getBoundingClientRect();
    return { scrollY, vertical: (rect.top + rect.bottom) / 2 - document.documentElement.clientHeight / 2,
      horizontal: (rect.left + rect.right) / 2 - document.documentElement.clientWidth / 2, focus: document.activeElement.textContent };
  })()`);
  assert.ok(geometry.scrollY > 900 && Math.abs(geometry.vertical) < 2 && Math.abs(geometry.horizontal) < 2
    && geometry.focus === 'Cancel', JSON.stringify(geometry));
  for (let count = 0; count < 6; count++) {
    await key('Tab', 9, count % 2 ? 8 : 0);
    assert.equal(await evaluate("document.activeElement.id === 'background' || document.activeElement.id === 'open'"), false);
  }
  const button = await evaluate("(() => { const r = document.querySelector('#background').getBoundingClientRect(); return {x:r.x+3,y:r.y+3}; })()");
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', button: 'left', clickCount: 1, ...button });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', button: 'left', clickCount: 1, ...button });
  assert.equal(await evaluate("document.querySelector('#background').textContent"), 'Background 0');
  await evaluate('changeBusy(true)');
  await until("Boolean(document.querySelector('dialog [role=status]'))");
  await key('Escape', 27);
  assert.equal(await evaluate("document.querySelector('dialog').open"), true);
  await evaluate('changeBusy(false)');
  await until("!document.querySelector('dialog [role=status]')");
  await key('Escape', 27);
  await until("!document.querySelector('dialog')");
  assert.equal(await evaluate("document.activeElement.id"), 'open');
  const inline = await evaluate(`(() => {
    const element = document.querySelector('#inline-feedback');
    return { role: element.getAttribute('role'), text: element.textContent, severity: element.dataset.severity };
  })()`);
  assert.equal(inline.role, 'status');
  assert.equal(inline.severity, 'warning');
  assert.match(inline.text, /Warning.*Apply the edits before exporting.*pending_edit_conflict/);
  await evaluate("document.querySelector('#notice').focus({ preventScroll: true }); document.querySelector('#notice').click()");
  await until("document.querySelector('dialog')?.matches(':modal') && document.activeElement.textContent === 'OK'");
  const notice = await evaluate(`(() => {
    const dialog = document.querySelector('dialog');
    const description = document.getElementById(dialog.getAttribute('aria-describedby'));
    return { text: description.textContent, buttons: [...dialog.querySelectorAll('button')].map(button => button.textContent) };
  })()`);
  assert.deepEqual(notice.buttons, ['OK']);
  assert.match(notice.text, /Error.*target may have received it.*Check the target.*replay_delivery/);
  await key('Escape', 27);
  await until("!document.querySelector('dialog')");
  assert.equal(await evaluate("document.activeElement.id"), 'notice');
  console.log('Edge checks passed: confirmation centering, focus, keyboard, backdrop, progress, inline feedback and modal feedback.');
} finally {
  socket?.close();
  edge?.kill();
  await server.close();
}
