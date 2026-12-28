// node tests/service.mjs [path to deck.exe]   (needs: ./build.ps1 build). Uses its own port, so Deck may be running.
// Pairing and permissions, over loopback only. Never touches the mic, the volume or the keyboard.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const dir = mkdtempSync(join(tmpdir(), 'deck-test-'));
const PC = 'localhost:8799', LAN = '127.0.0.2:8799';
const start = () => spawn(process.argv[2] ?? 'target/debug/deck.exe', ['--hidden'], { env: { ...process.env, DECK_DIR: dir, DECK_PORT: '8799', DECK_LAN_IP: '127.0.0.2' }, stdio: 'ignore' });
const post = (host, path, body, origin = `http://${host}`) => fetch(`http://${host}${path}`, {
  method: 'POST', headers: { origin, 'content-type': 'application/json' }, body: JSON.stringify(body ?? {}) });

async function up() {
  for (let i = 0; i < 50; i++) { try { return await fetch(`http://${PC}/`); } catch { await new Promise(r => setTimeout(r, 100)); } }
  throw new Error('service did not start');
}
// A socket that queues messages; next(type) waits for one, and null means the socket closed.
function open(host, origin = `http://${host}`) {
  const ws = new WebSocket(`ws://${host}/ws`, { headers: { origin } }), inbox = [], waiting = [];
  const push = m => { const i = waiting.findIndex(w => m === null || w.t === m.t); if (i < 0) inbox.push(m); else waiting.splice(i, 1)[0].ok(m); };
  ws.onmessage = e => push(JSON.parse(e.data)); ws.onclose = () => { push(null); while (waiting.length) push(null); };
  ws.onerror = () => {};
  return {
    ready: new Promise(ok => { ws.addEventListener('open', () => ok(true)); ws.addEventListener('close', () => ok(false)); }),
    send: m => ws.send(JSON.stringify(m)), close: () => ws.close(),
    next: t => { const i = inbox.findIndex(m => m === null || m.t === t); if (i >= 0) return Promise.resolve(inbox[i] === null ? null : inbox.splice(i, 1)[0]);
      return new Promise((ok, no) => { waiting.push({ t, ok }); setTimeout(() => no(new Error(`no ${t}`)), 4000).unref(); }); },
  };
}

let app = start();
try {
  await up();
  // What each side can reach
  assert.equal((await fetch(`http://${PC}/pc.html`)).status, 200);
  assert.equal((await fetch(`http://${LAN}/`)).status, 200);
  assert.equal((await fetch(`http://${LAN}/pc.html`)).status, 404, 'devices cannot open the editor');
  assert.equal((await post(LAN, '/pair-code')).status, 404, 'devices cannot invite others');
  assert.equal((await post(LAN, '/show')).status, 404, 'devices cannot pop up the window');
  assert.equal((await post(PC, '/pair-code', {}, 'https://evil.example')).status, 403, 'other websites are refused');
  assert.equal(await open(PC, 'https://evil.example').ready, false, 'other websites cannot open a socket');

  // Pairing: single use
  const { url, svg } = await (await post(PC, '/pair-code')).json();
  assert.ok(url.startsWith(`http://${LAN}/#pair=`) && svg.includes('<svg'));
  const code = url.split('=')[1];
  assert.equal((await post(LAN, '/pair', { code: 'x'.repeat(32) })).status, 403);
  const { token } = await (await post(LAN, '/pair', { code, name: 'iPad' })).json();
  assert.match(token, /^[0-9a-f]{32}$/);
  assert.equal((await post(LAN, '/pair', { code, name: 'again' })).status, 403, 'code works once');

  // Connecting
  const stranger = open(LAN); await stranger.ready; stranger.send({ t: 'auth', token: 'nope' });
  assert.ok(await stranger.next('denied'));
  const pc = open(PC); await pc.ready;
  const { pages } = await pc.next('layout');
  assert.deepEqual(Object.keys(pages), ['home', 'game', 'work']);
  let deck = open(LAN); await deck.ready; deck.send({ t: 'auth', token });
  assert.ok(await deck.next('layout')); assert.ok(await deck.next('live'));

  // Permissions
  deck.send({ t: 'layout', pages }); assert.ok(await deck.next('err'), 'devices cannot edit the layout');
  assert.ok(await deck.next('layout'), 'a refused edit gets the real layout back');
  deck.send({ t: 'autostart', on: true }); assert.ok(await deck.next('err'), 'devices cannot change startup');
  deck.send({ t: 'revoke', id: 'x' }); assert.ok(await deck.next('err'));
  deck.send({ t: 'press', id: 'missing' }); assert.ok(await deck.next('err'));
  deck.send({ t: 'press', id: 'fgame' }); assert.ok(await deck.next('err'));
  deck.send({ t: 'vol', v: 900 }); assert.ok(await deck.next('err'));

  // Editing on the PC reaches the deck and survives a restart; bad hotkeys are refused
  pages.home.items[3].label = 'Đổi tên'; pc.send({ t: 'layout', pages });
  assert.equal((await deck.next('layout')).pages.home.items[3].label, 'Đổi tên');
  pages.home.items[3].hotkey = 'Ctrl + Nope'; pc.send({ t: 'layout', pages });
  assert.match((await pc.next('err')).msg, /Nope/);
  const gone = new Promise(r => app.on('exit', r)); app.kill(); await gone;
  app = start(); await up();
  deck = open(LAN); await deck.ready; deck.send({ t: 'auth', token });
  assert.equal((await deck.next('layout')).pages.home.items[3].label, 'Đổi tên');

  // Removing a device cuts it off at once
  const pc2 = open(PC); await pc2.ready;
  const { list } = await pc2.next('devices');
  assert.equal(list[0].name, 'iPad'); assert.ok(!JSON.stringify(list).includes(token), 'tokens never leave the service');
  pc2.send({ t: 'revoke', id: list[0].id });
  assert.ok(await deck.next('denied'));
  assert.equal(readFileSync(join(dir, 'devices.json'), 'utf8'), '[]');
  console.log('ok');
} finally {
  app.kill(); await new Promise(r => setTimeout(r, 200)); rmSync(dir, { recursive: true, force: true });
}
process.exit();
