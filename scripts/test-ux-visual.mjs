
import assert from 'node:assert/strict';
import { mkdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

const [port, size, output, done] = process.argv.slice(2);
const [width, height] = size.split('x').map(Number);
await mkdir(output, { recursive: true });
let socket;
try {
  let page;
  for (let i = 0; i < 120 && !page; i++) {
    const tabs = await fetch('http://127.0.0.1:' + port + '/json/list')
      .then((response) => response.json()).catch(() => []);
    page = tabs.find((tab) => tab.type === 'page' && tab.url.startsWith('http://tauri.localhost'));
    if (!page) await sleep(150);
  }
  assert.ok(page, 'Local Tauri WebView did not become available');
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });
  const awaiting = new Map();
  let id = 0;
  socket.addEventListener('message', ({ data }) => {
    const reply = JSON.parse(data);
    awaiting.get(reply.id)?.(reply);
    awaiting.delete(reply.id);
  });
  async function send(method, params = {}) {
    const current = ++id;
    const reply = new Promise((resolve) => awaiting.set(current, resolve));
    socket.send(JSON.stringify({ id: current, method, params }));
    const result = await Promise.race([reply, sleep(5000).then(() => ({ error: { message: 'CDP timeout: ' + method } }))]);
    if (result.error) throw Error(result.error.message);
    return result.result;
  }
  async function evaluate(expression) {
    const result = await send('Runtime.evaluate', { expression, returnByValue: true });
    if (result.exceptionDetails) throw Error(result.exceptionDetails.text);
    return result.result.value;
  }
  const click = (label) => evaluate('[...document.querySelectorAll("button")].find(x => (x.getAttribute("aria-label") || x.textContent.trim()) === ' + JSON.stringify(label) + ')?.click()');
  async function until(expression) {
    for (let attempt = 0; attempt < 40; attempt++) {
      if (await evaluate(expression)) return;
      await sleep(100);
    }
    assert.fail('Missing fixture state: ' + expression);
  }
  async function capture(name) {
    await sleep(160);
    const result = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
    const png = Buffer.from(result.data, 'base64');
    assert.equal(png.readUInt32BE(16), width);
    assert.equal(png.readUInt32BE(20), height);
    await writeFile(resolve(output, size + '-' + name + '.png'), png, { flag: 'wx' });
  }
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  await until('Boolean(document.querySelector(".sidebar"))');
  for (const name of ['Home', 'Record', 'Editor', 'Library', 'Import Workflow', 'Export Workflow', 'Replay', 'Settings']) {
    await click(name);
    await until('document.querySelectorAll("main h1").length === 1 && document.querySelector("main h1")?.textContent === ' + JSON.stringify(name === "Record" ? "Recording" : name));
    assert.equal(await evaluate('(() => { const m=document.querySelector("main"); return !!m && m.scrollWidth <= m.clientWidth+1; })()'), true, name + ' horizontal overflow');
    if (name === 'Editor') {
      await until('document.querySelectorAll(".step-navigation button").length === 24');
      await evaluate('(() => { const Step=document.querySelectorAll(".step-navigation button")[7]; Step.scrollIntoView({block:"nearest"}); Step.click(); })()');
      await until('document.querySelector(".step-navigation [aria-current=step]")?.textContent.includes("8.")');
      await click('Show screenshot');
      await until('document.querySelector(".capture-marker-stage img")?.naturalWidth === 320 && Boolean(document.querySelector(".capture-marker"))');
      assert.equal(await evaluate('(() => { const image=document.querySelector(".capture-marker-stage img").getBoundingClientRect(); const marker=document.querySelector(".capture-marker").getBoundingClientRect(); return Math.abs(marker.left+marker.width/2-(image.left+image.width*64.5/320))<1 && Math.abs(marker.top+marker.height/2-(image.top+image.height*90.5/180))<1; })()'), true, 'click marker follows image scale');
      await evaluate('document.querySelector(".capture-marker-toggle input").click()');
      await until('!document.querySelector(".capture-marker")');
      await evaluate('document.querySelector(".capture-marker-toggle input").click()');
      await until('Boolean(document.querySelector(".capture-marker"))');
    }
    if (name === 'Library' || name === 'Export Workflow') {
      await until('document.querySelectorAll(".library-row").length === 3');
      await until('[...document.querySelectorAll(".library-actions button")].filter(button => button.getAttribute("aria-label")?.startsWith("Export PDF for ")).length === 3');
      await until('[...document.querySelectorAll(".library-actions button")].filter(button => button.getAttribute("aria-label")?.startsWith("Export .showhow for ")).length === 3');
    }
    if (name === 'Import Workflow') await until('document.querySelector("main button")?.textContent === "Choose .showhow file"');
    if (name === 'Settings') await until('document.querySelector("main")?.textContent.includes("Created by Ameen Maheen.") && document.querySelector("main")?.textContent.includes("MIT License")');
    await capture(name.toLowerCase());
  }
  await click('Library');
  await click('Refresh library');
  await until('document.querySelectorAll(".library-row").length === 3');
  await evaluate('(() => { const select=document.querySelector(".library-filters select"); select.value="ascending"; select.dispatchEvent(new Event("change",{bubbles:true})); })()');
  await until('document.querySelector(".library-summary strong")?.textContent === "Synthetic workflow 1"');
  await evaluate('(() => { const select=document.querySelector(".library-filters select"); select.value="descending"; select.dispatchEvent(new Event("change",{bubbles:true})); })()');
  await until('document.querySelector(".library-summary strong")?.textContent === "Synthetic workflow 3"');
  await evaluate('document.querySelector(".library-actions .danger-action").click()');
  await until('Boolean(document.querySelector("dialog:modal"))');
  await capture('delete-confirmation');
  await click('Cancel');
  await evaluate('(() => { const el=document.querySelector("input[type=search]"); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value").set.call(el,"No such workflow"); el.dispatchEvent(new Event("input",{bubbles:true})); })()');
  await until('document.querySelector("main").textContent.includes("No matching workflows.")');
  await capture('library-empty-search');
  await click('Save Workflow');
  await until('document.querySelector("dialog:modal")?.textContent.includes("Workflow saved")');
  await until('document.querySelectorAll(".library-row").length === 3');
  await capture('save-confirmation');
  await click('OK');
} finally {
  socket?.close();
  await writeFile(done, '');
}
