// node tests/service.mjs [path to deck.exe]   (needs: ./build.ps1 build). Uses its own port, so Deck may be running.
// Pairing and permissions, over loopback only. Never touches the mic, the volume or the keyboard.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fakeGmail } from './imap.mjs';
import { createServer } from 'node:http';

const dir = mkdtempSync(join(tmpdir(), 'deck-test-'));
const front = join(dir, 'front.txt'), PC = 'localhost:8799', LAN = '127.0.0.2:8799';
const PASS = 'abcdefghijklmnop', gmail = await fakeGmail(['me@example.com', 'work@example.com'], PASS);
const start = () => spawn(process.argv[2] ?? 'target/debug/deck.exe', ['--hidden'], { env: { ...process.env, DECK_DIR: dir, DECK_PORT: '8799', DECK_LAN_IP: '127.0.0.2', DECK_IMAP: gmail.address, DECK_FRONT: front }, stdio: 'ignore' });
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
  // A silent device is dropped after 10 s, so ping like the real page does.
  setInterval(() => ws.readyState === 1 && ws.send('{"t":"ping"}'), 2000).unref();
  return {
    ready: new Promise(ok => { ws.addEventListener('open', () => ok(true)); ws.addEventListener('close', () => ok(false)); }),
    send: m => ws.send(JSON.stringify(m)), close: () => ws.close(),
    next: t => { const i = inbox.findIndex(m => m === null || m.t === t); if (i >= 0) return Promise.resolve(inbox[i] === null ? null : inbox.splice(i, 1)[0]);
      return new Promise((ok, no) => { waiting.push({ t, ok }); setTimeout(() => no(new Error(`no ${t}`)), 4000).unref(); }); },
  };
}

let app = start();
const quit = () => { const gone = new Promise(r => app.on('exit', r)); app.kill(); return gone; };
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
  for (const t of ['check', 'machine', 'machine_off', 'service', 'service_off']) { deck.send({ t, kind: 'machine', link: '127.0.0.1:1' }); assert.ok(await deck.next('err'), `devices cannot ${t}`); }
  deck.send({ t: 'revoke', id: 'x' }); assert.ok(await deck.next('err'));
  deck.send({ t: 'press', id: 'missing' }); assert.ok(await deck.next('err'));
  deck.send({ t: 'press', id: 'fgame' }); assert.ok(await deck.next('err'));
  deck.send({ t: 'vol', v: 900 }); assert.ok(await deck.next('err'));

  // Editing on the PC reaches the deck and survives a restart; bad hotkeys are refused
  pages.home.items[3].label = 'Đổi tên'; pc.send({ t: 'layout', pages });
  assert.equal((await deck.next('layout')).pages.home.items[3].label, 'Đổi tên');
  pages.home.items[3].hotkey = 'Ctrl + Nope'; pc.send({ t: 'layout', pages });
  assert.match((await pc.next('err')).msg, /Nope/);
  await quit();
  app = start(); await up();
  deck = open(LAN); await deck.ready; deck.send({ t: 'auth', token });
  assert.equal((await deck.next('layout')).pages.home.items[3].label, 'Đổi tên');

  // Macros: only valid steps are stored; a second press stops one that is running
  assert.equal((await fetch(`http://${LAN}/apps`)).status, 404, 'devices cannot list the apps');
  const apps = await (await fetch(`http://${PC}/apps`)).json();
  assert.ok(apps.length > 5 && apps.every(a => a.length === 2 && a[0] && a[1]));
  const pc1 = open(PC); await pc1.ready;
  const now = (await pc1.next('layout')).pages, it = now.home.items[3], put = async steps => { it.steps = steps; pc1.send({ t: 'layout', pages: now }); };
  await put([{ do: 'run', v: 'cmd' }]); assert.match((await pc1.next('err')).msg, /bước/);
  await pc1.next('layout'); await put([{ do: 'wait', v: 30 }]);
  assert.equal((await deck.next('layout')).pages.home.items[3].steps, undefined, 'what a macro types stays on the PC');
  assert.deepEqual((await pc1.next('layout')).pages.home.items[3].steps, [{ do: 'wait', v: 30 }]);
  deck.send({ t: 'press', id: it.id }); deck.send({ t: 'press', id: it.id });
  assert.match((await deck.next('err')).msg, /dừng/);
  await put([{ do: 'app', v: 'no-such-app', name: 'Lạ' }]); await deck.next('layout');
  deck.send({ t: 'press', id: it.id }); assert.match((await deck.next('err')).msg, /Không tìm thấy ứng dụng Lạ/);

  // Gmail: only the PC may connect it, a refusal stops, unread mail reaches the deck, and new mail raises a banner once
  const pc2 = open(PC); await pc2.ready;
  const until = async (who, t, ok) => { for (;;) { const m = await who.next(t); if (ok(m)) return m; } };
  deck.send({ t: 'gmail', user: 'me@example.com', pass: PASS }); assert.ok(await deck.next('err'), 'devices cannot connect an account');
  await until(deck, 'mail', m => m.state === 'off');
  pc2.send({ t: 'gmail', user: 'me@example.com', pass: 'my real password' }); assert.match((await pc2.next('err')).msg, /16/);
  pc2.send({ t: 'gmail', user: 'me@example.com', pass: 'aaaabbbbccccdddd' });
  let answer = await pc2.next('checked'); assert.ok(!answer.ok && /Invalid credentials/.test(answer.text));
  await until(pc2, 'gmail', m => m.accounts.length === 1); await until(pc2, 'gmail', m => m.accounts.length === 0);
  assert.equal(gmail.log.filter(c => c.startsWith('LOGIN')).length, 1, 'a refused password is not tried again');
  gmail.add('=?UTF-8?B?VGjhuqd5?= <thay@example.edu>', 'cu');
  pc2.send({ t: 'gmail', user: 'me@example.com', pass: 'abcd efgh ijkl mnop' });
  let box = await until(deck, 'mail', m => m.unread === 1);
  assert.deepEqual([box.list[0].from, box.list[0].addr, box.list[0].subject], ['Thầy', 'thay@example.edu', 'cu']);
  gmail.add('Bank <bank@example.com>', '<img src=x onerror=alert(1)>');
  assert.deepEqual(await deck.next('notify'), { t: 'notify', from: 'Bank', subject: '<img src=x onerror=alert(1)>', more: 0, to: '' }, 'only the mail that just came');
  await until(deck, 'mail', m => m.unread === 2);
  gmail.drop(); gmail.add('Late <late@example.com>', 'while offline');
  await until(pc2, 'gmail', m => m.accounts[0].state === 'offline');
  assert.ok(gmail.log.every(c => !/SELECT|STORE|BODY\[|TEXT/.test(c)), 'nothing that could change the mailbox or read a mail');
  await quit(); app = start(); await up();
  deck = open(LAN); await deck.ready; deck.send({ t: 'auth', token });
  box = await until(deck, 'mail', m => m.unread === 3);
  assert.equal(box.list[0].subject, 'while offline', 'the account survives a restart');
  const pc3 = open(PC); await pc3.ready;
  assert.ok(!JSON.stringify([await pc3.next('gmail'), await pc3.next('mail')]).includes(PASS), 'the password never comes back out');
  // Another computer: Glances v4 here (404 for v5), one service up and one down
  const glances = createServer((q, r) => { const ok = q.url === '/api/4/quicklook'; r.writeHead(ok ? 200 : 404).end(ok ? '{"cpu":7.4,"mem":60.4,"swap":3.1}' : '{}'); });
  await new Promise(ok => glances.listen(0, '127.0.0.1', ok));
  const at = String(glances.address().port);
  const check = async (kind, link) => { pc3.send({ t: 'check', kind, link }); return (await until(pc3, 'checked', m => m.for === link)).ok; };
  assert.equal(await check('machine', 'not a link'), false);
  assert.equal(await check('machine', '127.0.0.1:1'), false);
  assert.equal(await check('machine', `http://127.0.0.1:${at}/`), true);
  pc3.send({ t: 'service', link: '80' }); assert.ok(await pc3.next('err'), 'a service needs a computer first');
  pc3.send({ t: 'machine', link: `http://127.0.0.1:${at}/` }); await until(deck, 'machine', m => m.state === 'on');
  assert.deepEqual([await check('service', at), await check('service', '1')], [true, false]);
  pc3.send({ t: 'service', link: at, name: 'Web' }); pc3.send({ t: 'service', link: '1', name: 'Nothing' });
  const seen = await until(deck, 'machine', m => m.state === 'on' && m.services.length === 2);
  assert.deepEqual([seen.cpu, seen.ram, seen.swap, seen.services], [7, 60, 3, [{ name: 'Web', ok: true }, { name: 'Nothing', ok: false }]]);
  assert.ok(!JSON.stringify(seen).includes('127.0.0.1'), 'devices never learn the address');
  glances.close(); glances.closeAllConnections();
  await until(deck, 'machine', m => m.state === 'offline' && m.cpu === null);
  assert.equal((await until(deck, 'notify', m => m.kind === 'alert' && m.from === '127.0.0.1')).up, false, 'a lost computer raises an alert');
  assert.match((await until(pc3, 'target', m => m.why)).why, /Glances/);
  // A page follows its programs; devices learn only which page
  assert.equal((await fetch(`http://${LAN}/windows`)).status, 404, 'devices cannot list open programs');
  assert.ok((await (await fetch(`http://${PC}/windows`)).json()).every(w => w.length === 2 && w[0] === w[0].toLowerCase() && w[1]));
  const paged = (await until(pc3, 'layout', m => m.pages)).pages, folder = paged.home.items.find(i => i.type === 'folder').page;
  paged[folder].apps = ['mygame.exe']; pc3.send({ t: 'layout', pages: paged });
  assert.ok(!JSON.stringify(await until(deck, 'layout', m => m.pages)).includes('mygame'), 'devices do not learn the program');
  writeFileSync(front, 'mygame.exe');
  assert.deepEqual(await until(deck, 'auto', m => m.page), { t: 'auto', page: folder });
  writeFileSync(front, 'other.exe');
  assert.deepEqual(await until(deck, 'auto', m => m.page === null), { t: 'auto', page: null });
  paged.home.apps = ['mygame.exe']; pc3.send({ t: 'layout', pages: paged });
  assert.match((await pc3.next('err')).msg, /mygame/, 'one page per program');
  await until(pc3, 'layout', m => !m.pages.home.apps && m.pages[folder].apps);
  delete paged.home.apps; pc3.send({ t: 'layout', pages: paged }); // the next part reads the layout again
  // A link button: watched, warns after two failures in a row and once when it is back, and sends only what the PC set
  let status = 200; const calls = [];
  const site = createServer((q, r) => { if (q.url !== '/health') calls.push(`${q.method} ${q.url}`); r.writeHead(q.url === '/health' ? status : 204).end(); });
  await new Promise(ok => site.listen(0, '127.0.0.1', ok));
  const web = `http://127.0.0.1:${site.address().port}`;
  assert.deepEqual([await check('link', `${web}/health`), await check('link', 'http://127.0.0.1:1/'), await check('link', 'ftp://x')], [true, false, false]);
  const full = (await until(pc3, 'layout', m => m.pages)).pages;
  full.home.items = full.home.items.filter(i => i.id !== 'lock');
  const button = { id: 'site', type: 'link', label: 'Web', icon: 'browser', w: 1, h: 1, link: `${web}/health`, send: { link: `${web}/restart?key=SECRET`, method: 'POST' } };
  full.home.items.push(button);
  const layout = () => pc3.send({ t: 'layout', pages: full });
  layout();
  const sentDown = JSON.stringify(await until(deck, 'layout', m => m.pages.home.items.some(i => i.id === 'site')));
  assert.ok(!/SECRET|127\.0\.0\.1|hotkey|Ctrl/.test(sentDown) && sentDown.includes('"send":true'), 'devices see neither links nor hotkeys');
  await until(deck, 'links', m => m.list.site?.ok);
  status = 502; layout();
  await until(deck, 'links', m => m.list.site?.text === 'Lỗi 502');
  assert.deepEqual(await until(deck, 'notify', m => m.kind === 'alert' && m.from === 'Web' && m.subject === 'Lỗi 502'), { t: 'notify', kind: 'alert', up: false, from: 'Web', subject: 'Lỗi 502' });
  status = 200; layout();
  assert.equal((await until(deck, 'notify', m => m.kind === 'alert' && m.from === 'Web')).up, true);
  assert.deepEqual(calls, [], 'watching never sends');
  deck.send({ t: 'press', id: 'site' });
  assert.deepEqual(await deck.next('sent'), { t: 'sent', id: 'site', ok: true, text: 'Đã gửi' });
  assert.deepEqual(calls, ['POST /restart?key=SECRET']);
  button.send.method = 'DELETE'; layout(); assert.ok(await pc3.next('err'), 'only GET and POST');
  button.send.method = 'POST'; site.close(); site.closeAllConnections();
  // A second account joins the same list; removing one leaves the other
  pc3.send({ t: 'gmail', user: 'work@example.com', pass: PASS });
  box = await until(deck, 'mail', m => m.unread === 6);
  assert.deepEqual([...new Set(box.list.map(m => m.to))].sort(), ['me@example.com', 'work@example.com']);
  deck.send({ t: 'gmail_off', user: 'me@example.com' }); assert.ok(await deck.next('err'), 'devices cannot remove an account');
  await quit(); app = start(); await up();
  deck = open(LAN); await deck.ready; deck.send({ t: 'auth', token }); await until(deck, 'mail', m => m.unread === 6);
  const pc4 = open(PC); await pc4.ready;
  assert.equal((await until(pc4, 'target', m => m.target)).target.services.length, 2, 'the computer survives a restart');
  pc4.send({ t: 'service_off', link: '127.0.0.1:1' }); await until(pc4, 'target', m => m.target?.services.length === 1);
  pc4.send({ t: 'machine_off' }); await until(deck, 'machine', m => m.state === 'off');
  pc4.send({ t: 'gmail_off', user: 'ME@example.com' }); await until(deck, 'mail', m => m.unread === 3 && m.state === 'on');
  pc4.send({ t: 'gmail_off', user: 'work@example.com' }); await until(pc4, 'gmail', m => !m.accounts.length);
  assert.equal((await until(deck, 'mail', m => m.state === 'off')).list.length, 0);

  // Removing a device cuts it off at once
  const { list } = await pc4.next('devices');
  assert.equal(list[0].name, 'iPad'); assert.ok(!JSON.stringify(list).includes(token), 'tokens never leave the service');
  pc4.send({ t: 'revoke', id: list[0].id });
  assert.ok(await deck.next('denied'));
  assert.equal(readFileSync(join(dir, 'devices.json'), 'utf8'), '[]');
  console.log('ok');
} finally {
  app.kill(); await new Promise(r => setTimeout(r, 200)); rmSync(dir, { recursive: true, force: true });
}
process.exit();
