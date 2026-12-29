// node tests/page.mjs [path to deck.exe]   (needs: ./build.ps1 build, and Edge, which Windows has).
// Clicks through the PC window and a paired deck in a hidden browser. Never touches the mic, the volume, the keyboard or
// the startup setting. COVER=<file> also writes down which parts of the pages ran.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fakeGmail } from './imap.mjs';

const dir = mkdtempSync(join(tmpdir(), 'deck-test-')), front = join(dir, 'front.txt'), PC = 'localhost:8797', PASS = 'abcdefghijklmnop';
mkdirSync(join(dir, 'deck')); // an install from before there was a language stays Vietnamese
const gmail = await fakeGmail(['me@example.com'], PASS);
const start = () => spawn(process.argv[2] ?? 'target/debug/deck.exe', ['--hidden'], { stdio: 'ignore', env: { ...process.env, DECK_DIR: join(dir, 'deck'), DECK_PORT: '8797', DECK_LAN_IP: '127.0.0.4', DECK_IMAP: gmail.address, DECK_FRONT: front } });
let app = start();
const edge = spawn(['ProgramFiles(x86)', 'ProgramFiles'].map(p => join(process.env[p], 'Microsoft/Edge/Application/msedge.exe')).find(existsSync),
  ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${join(dir, 'edge')}`, '--no-first-run', '--disable-sync', 'about:blank'], { stdio: 'ignore' });
const calls = [], site = createServer((q, r) => { calls.push(`${q.method} ${q.url}`); r.writeHead(q.url === '/api/5/quicklook' ? 200 : 204).end(q.url === '/api/5/quicklook' ? '{"cpu":5,"mem":6,"swap":7}' : ''); });
const frail = createServer((q, r) => r.end()); // goes down half way
for (const s of [site, frail]) await new Promise(ok => s.listen(0, '127.0.0.1', ok));
const at = `127.0.0.1:${site.address().port}`;

async function until(what, ask, ms = 8000) {
  for (const end = Date.now() + ms; ;) {
    const v = await Promise.resolve().then(ask).catch(() => null);
    if (v) return v;
    if (Date.now() > end) throw new Error(`never happened: ${what}`);
    await new Promise(r => setTimeout(r, 40));
  }
}
const cover = [];
async function open(url, width, height) {
  const port = await until('Edge starts', () => readFileSync(join(dir, 'edge/DevToolsActivePort'), 'utf8').split('\n')[0]);
  const { webSocketDebuggerUrl } = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' })).json();
  const ws = new WebSocket(webSocketDebuggerUrl), asked = new Map(), errors = [];
  let n = 0;
  await new Promise(ok => { ws.onopen = ok; });
  ws.onmessage = e => {
    const m = JSON.parse(e.data);
    if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    if (m.id) { const [ok, no] = asked.get(m.id); if (m.error) no(new Error(m.error.message)); else ok(m.result); }
  };
  const cdp = (method, params = {}) => new Promise((ok, no) => { asked.set(++n, [ok, no]); ws.send(JSON.stringify({ id: n, method, params })); });
  const js = async code => {
    const r = await cdp('Runtime.evaluate', { expression: code, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(`${code}: ${r.exceptionDetails.exception?.description}`);
    return r.result.value;
  };
  await cdp('Runtime.enable'); await cdp('Page.enable'); await cdp('Profiler.enable');
  if (process.env.COVER) await cdp('Profiler.startPreciseCoverage', { callCount: true, detailed: true });
  await cdp('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  const mouse = (type, x, y, buttons = 1) => cdp('Input.dispatchMouseEvent', { type, x, y, button: 'left', buttons, clickCount: 1 });
  const page = {
    js, mouse, errors,
    async go(to) { await page.count(); await cdp('Page.navigate', { url: to }); },
    async count() { if (process.env.COVER) cover.push(...(await cdp('Profiler.takePreciseCoverage')).result.filter(s => s.url.startsWith('http'))); },
    see: (what, code, ms) => until(what, () => js(code), ms),
    click: css => page.see(`a ${css} to click`, `(e => e && !e.disabled && (e.click(), true))(document.querySelector(${JSON.stringify(css)}))`),
    // A real press, as `click()` alone never reaches the tiles.
    async tap(css) {
      const [x, y] = await page.see(css, `(e => { const r = e?.getBoundingClientRect(); return r?.width && [r.x + r.width / 2, r.y + r.height / 2]; })(document.querySelector(${JSON.stringify(css)}))`);
      await mouse('mousePressed', x, y); await mouse('mouseReleased', x, y, 0);
    },
    fill: (css, v) => page.see(css, `(e => { if (!e) return; e.focus(); e.value = ${JSON.stringify(v)}; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); return true; })(document.querySelector(${JSON.stringify(css)}))`),
    async key(key, code, modifiers = 0) { for (const type of ['rawKeyDown', 'keyUp']) await cdp('Input.dispatchKeyEvent', { type, key, code, modifiers }); },
    toast: text => page.see(`the message "${text}"`, `document.getElementById('toast').textContent.includes(${JSON.stringify(text)})`),
  };
  await page.go(url);
  return page;
}
const saved = async () => (await (await fetch(`http://${PC}/export`)).json()).pages;
const button = async (id, ok) => until(`the change to ${id} is saved`, async () => ok(Object.values(await saved()).flatMap(p => p.items).find(i => i.id === id)));

try {
  await until('Deck starts', () => fetch(`http://${PC}/`));
  const pc = await open(`http://${PC}/pc.html`, 1400, 900);
  await pc.see('the sample layout', `document.querySelectorAll('#grid .tile').length === 13`);
  const sel = () => pc.js(`document.querySelector('#grid [aria-current]')?.dataset.id`);

  // A page that is full takes no more, and a deleted button comes back with undo
  await pc.click('[data-add=mini]'); await pc.toast('không đủ chỗ');
  await pc.click('[data-id=lock]'); await pc.click('[data-del]');
  await until('the button is gone', async () => !(await saved()).home.items.some(i => i.id === 'lock'));
  await pc.click('#undo'); await button('lock', i => i);

  // Hotkeys: pressed, picked, and one Deck cannot send is refused and put back
  await pc.click('[data-page=work]'); await pc.click('[data-add=key]');
  const key = await sel();
  await pc.js(`document.getElementById('fKey').focus()`);
  await pc.key('Control', 'ControlLeft', 2); await pc.key('K', 'KeyK', 2 | 8);
  await button(key, i => i?.hotkey === 'Ctrl + Shift + K');
  await pc.click('[data-key="Alt + Tab"]'); await button(key, i => i.hotkey === 'Alt + Tab');
  await pc.js(`document.getElementById('fKey').focus()`); await pc.key('Unidentified', 'Lang1');
  await pc.toast('Không hỗ trợ phím tắt'); await pc.see('the old one again', `document.getElementById('fKey').value === 'Alt + Tab'`);
  // Three edits at once: an answer to an earlier one never puts the old value back
  await pc.js(`(() => { window.seen = []; new MutationObserver(() => { const v = document.getElementById('fKey')?.value; if (v !== seen.at(-1)) seen.push(v); }).observe(document.getElementById('panel'), { childList: true }); })()`);
  for (const k of ['Win + D', 'Win + Tab', 'Alt + F4']) await pc.js(`document.querySelector('[data-key="${k}"]').click()`);
  await button(key, i => i.hotkey === 'Alt + F4'); await pc.click('[data-color]:last-child'); await button(key, i => i.color);
  assert.equal(await pc.js(`seen.join()`), 'Win + D,Win + Tab,Alt + F4');
  await pc.fill('#fName', 'Thử <b>'); await button(key, i => i.label === 'Thử <b>');
  assert.equal(await pc.js(`document.querySelectorAll('#grid b b').length`), 0, 'a name is text, never HTML');
  await pc.click('[data-icon=browser]'); await pc.click('[data-size="2x1"]');
  await button(key, i => i.icon === 'browser' && i.color && i.w === 2);
  await pc.click('[data-size="1x1"]');

  // Macros: steps are added, changed, moved and dropped
  await pc.click('[data-mode=many]'); await pc.click('[data-new=text]'); await pc.fill('[data-step="1"]', ' chữ ');
  await pc.click('[data-new=wait]'); await pc.fill('[data-step="2"]', '99');
  await button(key, i => i.steps?.length === 3 && i.steps[1].v === ' chữ ' && i.steps[2].v === 60);
  await pc.click('[data-up="2"]'); await pc.click('[data-drop="0"]'); await pc.fill('[data-step="0"]', '30'); await pc.click('[data-drop="1"]');
  await button(key, i => JSON.stringify(i.steps) === '[{"do":"wait","v":30}]');
  await pc.see('the Start menu', `document.getElementById('fApp').length > 5`);
  await pc.fill('#fApp', '0'); await button(key, i => i.steps[1]?.do === 'app' && i.steps[1].v); await pc.click('[data-drop="1"]');
  await button(key, i => i.steps.length === 1);
  await pc.click('[data-add=key]');
  const other = await sel();
  await pc.click('[data-mode=many]'); await pc.click('.keys [data-key=Win]'); await pc.click('[data-new=key]');
  await pc.js(`document.querySelector('[data-step="1"]').focus()`); await pc.key('F9', 'F9');
  await button(other, i => i?.steps?.map(s => s.v).join() === 'Win,F9');
  await pc.click('[data-mode=one]'); await button(other, i => !i.steps); await pc.click('[data-del]');

  // Folders: opened, named, tied to a program, and deleted with everything inside
  await pc.click('[data-add=folder]');
  const folder = await sel();
  await pc.fill('#fName', 'Hộp'); await until('the page is renamed', async () => (await saved())[folder].name === 'Hộp');
  const follow = async () => {
    // Added and picked in one go, since the list of open windows fills itself again whenever the panel is drawn
    await pc.js(`(w => { w.add(new Option('Trò chơi', 'mygame.exe')); w.value = 'mygame.exe'; w.dispatchEvent(new Event('change', { bubbles: true })); })(document.getElementById('fWin'))`);
    await until('the page follows the program', async () => (await saved())[folder].apps?.[0] === 'mygame.exe');
  };
  await follow();
  await pc.click('[data-app]'); await until('it no longer does', async () => !(await saved())[folder].apps.length);
  await follow();
  await pc.click('[data-open=""]'); await pc.click('[data-add=folder]');
  await until('a folder in a folder', async () => Object.keys(await saved()).length === 5);

  // Links: checked before they are watched
  await pc.click(`[data-page=${folder}]`); await pc.click('[data-add=link]');
  const link = await sel();
  await pc.fill('#lForm input', 'ftp://x'); await pc.click('#lForm .btn'); await pc.see('a refusal', `document.querySelector('#lForm .warn')?.textContent.includes('http')`);
  await pc.fill('#lForm input', `http://${at}/`); await pc.click('#lForm .btn'); await pc.click('#lForm .go:not([hidden])');
  await button(link, i => i?.link === `http://${at}/`);
  await pc.click('[data-method=GET]'); await pc.click('[data-method=POST]'); await pc.fill('#lSend input', `http://${at}/go`); await pc.click('#lSend .btn.wide');
  await button(link, i => i.send?.method === 'POST');
  await pc.click('#lSend [data-try]'); await pc.toast('Đã gửi'); assert.ok(calls.includes('POST /go'));
  await pc.fill('#lSend input', ''); await pc.click('#lSend .btn.wide'); await button(link, i => !i.send); await pc.click('#undo');
  await pc.js(`document.querySelector('[data-id=${link}]').focus()`); await pc.key('Enter', 'Enter');
  await pc.click('#lNow button'); await button(link, i => !i.link && i.send); await pc.click('#undo'); await button(link, i => i.link); await pc.click(`[data-id=${link}]`);
  await pc.see('its state', `document.querySelector('#lNow small')?.textContent === 'Đang chạy'`);

  // Dragging: to any free cell, and Escape puts it back
  const drag = async (dx, end) => {
    await pc.see('nothing moves any more', `!document.getElementById('grid').getAnimations({ subtree: true }).length`);
    const [x, y, w] = await pc.js(`(r => [r.x + r.width / 2, r.y + r.height / 2, r.width])(document.querySelector('[data-id=${link}]').getBoundingClientRect())`);
    await pc.mouse('mousePressed', x, y); await pc.mouse('mouseMoved', x + dx * w / 2, y); await pc.mouse('mouseMoved', x + dx * w * 1.1, y);
    await end(); await pc.mouse('mouseReleased', x + dx * w * 1.1, y, 0);
  };
  const [was] = (await saved())[folder].items.filter(i => i.id === link).map(i => i.l);
  await drag(2, () => pc.key('Escape', 'Escape')); assert.deepEqual((await saved())[folder].items.find(i => i.id === link).l, was);
  await pc.js(`getSelection().selectAllChildren(document.getElementById('grid'))`); // a selection must not turn this into the browser's own drag
  await drag(2, () => {}); await button(link, i => i.l[0] === was[0] + 2 && i.l[1] === was[1]);
  await pc.click('[data-phone]'); await pc.see('upright', `document.getElementById('device').classList.contains('phone')`); await pc.click('#dev button');

  // The sidebar: its width, and pairing
  const wide = `+document.getElementById('split').ariaValueNow`, usual = await pc.js(wide);
  await pc.js(`document.getElementById('split').focus()`); await pc.key('ArrowRight', 'ArrowRight');
  await pc.see('wider', `${wide} === ${usual + 20}`); await pc.js(`document.getElementById('split').ondblclick()`); await pc.see('back', `${wide} === 260`);
  const edge1 = await pc.js(`(r => r.x + r.width / 2)(document.getElementById('split').getBoundingClientRect())`);
  await pc.mouse('mousePressed', edge1, 400); await pc.mouse('mouseMoved', edge1 + 50, 400); await pc.mouse('mouseReleased', edge1 + 50, 400, 0); await pc.see('dragged wider', `${wide} > 290`);
  await pc.click('[data-open=devices]'); await pc.click('#pair');
  const invite = await pc.see('the pairing link', `document.querySelector('#qr[open] .note')?.textContent.match(/http\\S+/)?.[0]`);
  const deck = await open(invite, 1000, 700);
  await pc.see('the new device', `document.querySelectorAll('#devs small').length === 1 && !document.getElementById('qr').open`);
  await deck.see('the deck', `document.querySelectorAll('#grid .tile').length === 13 && location.hash.startsWith('#t=')`);

  // The deck: folders, a macro stopped by a second press, a link that takes two taps
  await deck.tap('[data-id=fwork]'); await deck.see('the page', `document.getElementById('title').textContent === 'Làm việc'`);
  await deck.tap(`[data-id=${key}]`); await deck.tap(`[data-id=${key}]`); await deck.toast('Đã dừng macro');
  await deck.tap(`[data-id=${folder}]`); await deck.see('inside', `document.getElementById('title').textContent === 'Hộp'`);
  const sent = () => calls.filter(c => c === 'POST /go').length;
  await deck.tap(`[data-id=${link}]`); await deck.see('a second tap is asked for', `document.querySelector('.arm')`); assert.equal(sent(), 1);
  await deck.tap(`[data-id=${link}]`); await until('it is sent', () => sent() === 2); await deck.toast('Đã gửi');
  await deck.click('#back'); await deck.click('#back'); await deck.see('home', `document.getElementById('title').textContent === 'Chính'`);
  await deck.tap('[data-id=mini] .hd'); await deck.see('the computer', `document.querySelector('#sheet[open] h2')?.textContent === 'PC này'`); await deck.click('#sheet .chip');
  // What would reach the sound or the music of this PC is kept back here
  await deck.js(`window.kept = []; WebSocket.prototype.send = (real => function (m) { const { t, cmd, v } = JSON.parse(m); if (t === 'vol' || cmd) kept.push(cmd ?? v); else real.call(this, m); })(WebSocket.prototype.send)`);
  await deck.tap('[data-media=next]'); await deck.see('the next song', `kept.join() === 'next'`);
  if (await deck.js(`/\\d%/.test(document.querySelector('.t-vol').textContent)`)) { // a PC without speakers shows no number
    const [x, y, h] = await deck.js(`(r => [r.x + r.width / 2, r.y + r.height / 2, r.height])(document.querySelector('.t-vol').getBoundingClientRect())`);
    await deck.mouse('mousePressed', x, y); await deck.mouse('mouseMoved', x, y + 2 * h); await deck.see('silence', `kept.at(-1) === 0`); await deck.mouse('mouseReleased', x, y + 2 * h, 0);
    await deck.js(`document.querySelector('.t-vol').focus()`); await deck.key('ArrowUp', 'ArrowUp'); await deck.see('a step', `kept.at(-1) > 0`);
  }
  await deck.click('#awake'); await deck.toast('luôn sáng'); await deck.click('#awake');
  writeFileSync(front, 'mygame.exe'); await deck.see('the page of the program', `document.getElementById('title').textContent === 'Hộp'`);
  writeFileSync(front, 'other.exe'); await deck.see('and back', `document.getElementById('title').textContent === 'Chính'`);

  // Gmail: a wrong password is explained, a right one reaches the deck
  await pc.click('[data-sub=devices] .back'); await pc.click('[data-open=gmail]');
  const login = async pass => { await pc.fill('#gUser', 'me@example.com'); await pc.fill('#gPass', pass); await pc.click('#gmail .btn'); };
  await login('aaaabbbbccccdddd'); await pc.see('the refusal', `document.querySelector('#gmail .warn')?.textContent.includes('Gmail từ chối')`);
  await login(PASS); await pc.see('the account', `document.querySelector('#mails small')?.textContent.includes('Đang nhận thư')`);
  gmail.add('An <an@example.com>', '<i>chào</i>');
  await deck.see('the banner', `document.querySelector('#banner.show span')?.textContent.trim() === '<i>chào</i>'`);
  await deck.click('#banner'); await deck.see('the list', `document.querySelector('#sheet[open] article')?.textContent.includes('<i>chào</i>')`); await deck.click('#sheet .chip');
  await pc.click('#mails button'); await pc.see('no account', `!document.querySelector('#mails div')`);

  // Computers and their services
  await pc.click('[data-sub=gmail] .back'); await pc.click('[data-open=machines]');
  await pc.fill('#mForm input', at); await pc.fill('#mName', 'Mini'); await pc.click('#mForm .btn'); await pc.click('#mForm .go:not([hidden])');
  await pc.see('its load', `[...document.querySelectorAll('#mList button')].some(b => b.textContent.includes('CPU 5%, RAM 6%, Swap 7%'))`);
  await pc.click('#mList button:last-child'); await pc.fill('#sForm input', '1'); await pc.click('#sForm .btn'); await pc.see('no answer', `document.querySelector('#sForm .warn')`);
  await pc.fill('#sForm input', at.split(':')[1]); await pc.fill('#sName', 'Web'); await pc.click('#sForm .btn'); await pc.click('#sForm .go:not([hidden])');
  await pc.see('the service', `document.querySelector('#sNow small')?.textContent === 'Đang chạy'`);
  await pc.click('#sNow button'); await pc.see('no service', `!document.querySelector('#sNow div')`);
  await pc.click('[data-sub=box] .back'); await pc.click('[data-page=home]'); await pc.click('[data-id=mini]');
  await pc.js(`(s => { s.value = [...s.options].find(o => o.text === 'Mini').value; s.dispatchEvent(new Event('change', { bubbles: true })); })(document.getElementById('fMachine'))`);
  await button('mini', i => i.label === 'Mini'); await deck.see('the other computer', `document.querySelector('[data-id=mini]').textContent.includes('Mini')`); await pc.click('#undo');
  await pc.click('#mList [data-open=pc]'); await pc.fill('#sForm input', String(frail.address().port)); await pc.fill('#sName', 'Game'); await pc.click('#sForm .btn'); await pc.click('#sForm .go:not([hidden])');
  await pc.see('it is up', `document.querySelector('#sNow small')?.textContent === 'Đang chạy'`); frail.close(); frail.closeAllConnections();
  await deck.see('the warning', `document.querySelector('#banner.show[data-kind=down]')?.textContent.includes('Game · PC này')`, 25000);
  await deck.click('#banner'); await deck.see('it closes on a tap', `!document.querySelector('#banner.show')`);
  await deck.tap('[data-id=mini] .hd'); await deck.see('what is down', `document.querySelector('#sheet[open] .warn')?.textContent === 'Không trả lời'`); await deck.click('#sheet .chip');
  await pc.see('it is marked', `document.querySelector('#mList .warn')?.textContent === '1 dịch vụ không trả lời'`); await pc.click('#sNow button');
  await pc.click('[data-sub=box] .back'); await pc.click('#mList button:last-child'); await pc.click('#bOff'); await pc.see('only this PC', `document.querySelectorAll('#mList button').length === 1 && document.querySelector('[data-sub=box]').hidden`);

  // Layout files: what a file can do is shown first, and undo brings the old layout back
  const mine = await saved();
  await pc.click('[data-sub=machines] .back'); await pc.click('[data-open=layout]');
  const give = text => pc.js(`(() => { const d = new DataTransfer(); d.items.add(new File([${JSON.stringify(text)}], 'x.json')); const f = document.getElementById('iFile'); f.files = d.files; f.dispatchEvent(new Event('change')); })()`);
  for (const bad of ['{', '{"deck":1}']) { await give(bad); await pc.see('a bad file', `document.getElementById('iNote').classList.contains('warn')`); }
  await give(JSON.stringify({ deck: 1, pages: { home: { name: 'Mới', items: [{ id: 'z', type: 'link', label: 'Z', w: 1, h: 1, link: `http://${at}/z` }, { id: 'y', type: 'key', label: 'Y', w: 1, h: 1, steps: [{ do: 'text', v: 'rm' }] }] } } }));
  await pc.see('its contents', `!document.getElementById('iMore').hidden && /gõ "rm"[^]*theo dõi/.test(document.getElementById('iActs').textContent)`);
  await pc.click('#iGo'); await button('z', i => i && !i.link); await pc.click('#undo');
  await until('the old layout', async () => JSON.stringify(await saved()) === JSON.stringify(mine));

  // Deleting a folder takes its pages along
  await pc.click('[data-page=work]'); await pc.click(`[data-id=${folder}]`); await pc.click('[data-del]');
  await until('its pages are gone', async () => Object.keys(await saved()).join() === 'home,game,work');
  await pc.click('#ping'); await deck.see('the test banner', `document.querySelector('#banner.show')?.textContent.includes('Thông báo thử')`);

  // Deck closes and opens again: both pages say so, an edit made meanwhile is not lost in silence, and they come back alone
  app.kill(); await deck.see('the loss', `document.getElementById('link').textContent === 'Mất kết nối'`); await pc.toast('đang nối lại');
  await pc.click('[data-page=home]'); await pc.click('[data-id=lock]'); await pc.click('[data-del]'); await pc.toast('chưa được lưu');
  app = start(); await deck.see('the deck is back', `/ms|Đã nối/.test(document.getElementById('link').textContent)`, 15000);
  await pc.see('the window is back, with what was saved', `document.querySelector('[data-id=lock]') && !document.querySelector('.pc.off')`, 15000);
  await pc.click('[data-id=lock]'); await pc.click('[data-del]'); await until('now it is saved', async () => !(await saved()).home.items.some(i => i.id === 'lock'));

  // The language button changes both, and removing the device shuts it out
  await pc.count(); await deck.count(); await pc.click('#lang');
  for (const p of [pc, deck]) await p.see('English', `document.documentElement.lang === 'en' && document.querySelector('.tile')`);
  await pc.click('[data-open=devices]'); await pc.click('#devs button');
  await deck.see('the way back in', `!document.getElementById('notice').hidden && !localStorage.deckToken && /pair/i.test(document.getElementById('notice').textContent)`);
  await deck.go(invite.replace(/pair=.*/, 'pair=used')); await deck.go('about:blank'); await deck.go(invite);
  await deck.see('a used code', `!document.getElementById('notice').hidden`);
  await pc.click('[data-sub=devices] .back'); await pc.click('#reset'); await until('the sample layout', async () => (await saved()).home.items.length === 13);
  await pc.count(); await deck.count();
  assert.deepEqual([...pc.errors, ...deck.errors], [], 'no script errors');
  if (process.env.COVER) writeFileSync(process.env.COVER, JSON.stringify(cover));
  console.log('ok');
} finally {
  edge.kill(); app.kill(); await new Promise(r => setTimeout(r, 700)); rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
process.exit();
