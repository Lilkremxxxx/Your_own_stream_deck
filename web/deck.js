// Shared by the deck (index.html) and the PC editor (pc.html).
import { tr, said, LOCALE } from './lang.js';
const ICONS = {
  mic: '<rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v4"/>',
  micOff: '<path d="M15 9.3V5a3 3 0 0 0-5.9-.7M9 9v2a3 3 0 0 0 5.1 2.1M5 11a7 7 0 0 0 11.8 5.1M19 11a7 7 0 0 1-.6 2.8M12 18v4M3 3l18 18"/>',
  volume: '<path d="M11 5 6 9H3v6h3l5 4zM15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  windows: '<rect x="3" y="8" width="13" height="11" rx="2"/><path d="M8 8V6a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-3"/>',
  headphones: '<path d="M3 14v-2a9 9 0 0 1 18 0v2"/><rect x="3" y="14" width="4" height="7" rx="1.5"/><rect x="17" y="14" width="4" height="7" rx="1.5"/>',
  camera: '<path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2"/><circle cx="12" cy="12" r="3"/>',
  desktop: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
  lock: '<rect x="5" y="11" width="14" height="10" rx="2.5"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>',
  record: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3.5" fill="currentColor"/>',
  game: '<rect x="2" y="7" width="20" height="11" rx="5.5"/><path d="M8 10.5v4M6 12.5h4M15.5 13.5h.01M18 11.5h.01"/>',
  work: '<rect x="3" y="7" width="18" height="13" rx="2.5"/><path d="M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2M3 12h18"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  server: '<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/>',
  alert: '<path d="M12 4 2.8 19.5h18.4z"/><path d="M12 10v4.5M12 17.2h.01"/>',
  devices: '<rect x="3" y="4" width="13" height="16" rx="2.5"/><path d="M19 8.5h.5A1.5 1.5 0 0 1 21 10v8.5a1.5 1.5 0 0 1-1.5 1.5H19M8 17h3"/>',
  mail: '<rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="m4 7 8 6 8-6"/>',
  play: '<path d="M7 4.5v15l12-7.5z" fill="currentColor"/>',
  pause: '<path d="M8 5v14M16 5v14" stroke-width="3.5"/>',
  prev: '<path d="M18 6v12l-9-6zM6 6v12" fill="currentColor"/>',
  next: '<path d="M6 6v12l9-6zM18 6v12" fill="currentColor"/>',
  browser: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c4 4 4 14 0 18M12 3c-4 4-4 14 0 18"/>',
  code: '<path d="m8 7-5 5 5 5M16 7l5 5-5 5"/>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2.5"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>',
  key: '<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6.5 10h.01M10 10h.01M14 10h.01M17.5 10h.01M8 14h8"/>',
  star: '<path d="m12 3 2.7 5.7 6.3.8-4.6 4.3 1.200 6.200-5.600-3.100L6.400 20l1.200-6.200L3 9.500l6.300-.8z"/>',
  back: '<path d="m15 5-7 7 7 7"/>',
};
export const PICKABLE = { key: tr('Bàn phím'), windows: tr('Cửa sổ'), headphones: tr('Tai nghe'), camera: tr('Chụp màn hình'), desktop: tr('Màn hình'), lock: tr('Khóa'), record: tr('Quay'), game: 'Game', work: tr('Công việc'), folder: 'Folder', browser: 'Web', code: 'Code', copy: 'Copy', star: tr('Ngôi sao'), mic: 'Mic', volume: 'Loa' };
export const COLORS = { white: [tr('Trắng'), '#ffffff'], red: [tr('Đỏ'), '#ff7a72'], orange: [tr('Cam'), '#ffb340'], yellow: [tr('Vàng'), '#ffe066'], green: [tr('Xanh lá'), '#5de07f'], cyan: [tr('Xanh dương'), '#7fdcff'] };

export const icon = n => `<svg viewBox="0 0 24 24" aria-hidden="true">${ICONS[n] || ICONS.key}</svg>`;
export const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);

// Sample data; the Rust service will supply these.
// Unread mail as the PC last reported it. `state`: off, wait, on, offline or refused.
export const mail = { state: 'wait', unread: 0, bad: 0, list: [] };
export function mailNote() {
  return { off: tr('Chưa nối Gmail. Nối trong cửa sổ Deck trên PC.'), wait: tr('Đang nối Gmail'), refused: tr('Gmail từ chối đăng nhập. Xem cửa sổ Deck trên PC.'),
    offline: tr('Mất kết nối với Gmail, đang thử lại'), on: mail.list.length ? '' : tr('Không có thư chưa đọc') }[mail.state] || '';
}
// What the PC last saw at each link button, by button id: { ok, text }.
export const links = {};
export function mailTime(at) {
  const d = new Date(at), today = d.toDateString() === new Date().toDateString();
  return d.toLocaleString(LOCALE, today ? { hour: '2-digit', minute: '2-digit' } : { day: '2-digit', month: '2-digit' });
}
// The computers being watched, or null before the PC has said. Each has id, name, state (wait, on, offline), services,
// and cpu, ram and swap as percentages or null.
export const machines = { list: null };
// A tile that has not chosen a computer shows the first one that is not the PC itself.
export const machineOf = id => machines.list?.find(m => id ? m.id === id : m.id !== 'pc');
export function machineNote(m) {
  if (!m) return machines.list ? tr('Chưa chọn máy. Chọn trong cửa sổ Deck trên PC.') : tr('Đang kết nối');
  const down = m.services.filter(s => !s.ok).length;
  return { wait: tr('Đang kết nối'), offline: tr('Mất kết nối'), on: down ? tr`${down} dịch vụ không trả lời` : m.services.length ? tr('Dịch vụ đều chạy') : '' }[m.state];
}
// undefined = not connected yet, null = the PC has no such device.
export const live = { muted: undefined, vol: undefined, playing: false };

// One live connection to the Deck service. `on` maps message types to handlers; returns a send function.
export function connect(on, token) {
  let ws, seen, retry, ready = false, stopped = false;
  const down = () => { if (ready) { ready = false; on.status(false); } };
  function open() {
    clearTimeout(retry);
    if (ws) { ws.onclose = ws.onmessage = null; ws.close(); down(); }
    seen = performance.now();
    ws = new WebSocket(`ws://${location.host}/ws`);
    ws.onopen = () => { if (token) ws.send(JSON.stringify({ t: 'auth', token })); };
    ws.onclose = () => { down(); if (!stopped) retry = setTimeout(open, 1000); };
    ws.onmessage = e => {
      seen = performance.now();
      const m = JSON.parse(e.data);
      if (m.t === 'denied') stopped = true;
      else if (!ready) { ready = true; on.status(true); }
      if (m.t === 'lang' && m.v !== document.documentElement.lang) return location.reload();
      if (m.t === 'pong') on.latency?.(performance.now() - m.at); else on[m.t]?.(m);
    };
  }
  const send = msg => { if (ready) ws.send(JSON.stringify(msg)); return ready; };
  // Wi-Fi can vanish without closing the socket, so silence counts as disconnected.
  const check = limit => {
    if (stopped) return;
    if (performance.now() - seen > limit) open(); else send({ t: 'ping', at: performance.now() });
  };
  setInterval(check, 2000, 5000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) check(2500); });
  open();
  return send;
}

// Columns and rows of the two grids. Each tile keeps its own cell in both: it.l on a wide screen, it.p on a tall one.
export const SHAPES = { l: [6, 4], p: [4, 6] };

// A cell for every tile, or null when they cannot all fit. Tiles stay where they are unless `hold` ({ id, at }), the tile
// being dragged or resized, needs their cells; those move into the space it left, or else the nearest free one.
export function arrange(items, shape, hold) {
  const [cols, rows] = SHAPES[shape];
  if (items.reduce((n, i) => n + i.w * i.h, 0) > cols * rows) return null;
  const clamp = (v, max) => Math.min(Math.max(v, 0), max);
  const inside = (it, at) => Array.isArray(at) && at.every(Number.isInteger) ? [clamp(at[0], cols - it.w), clamp(at[1], rows - it.h)] : null;
  const mask = (it, [x, y]) => {
    let m = 0;
    for (let j = 0; j < it.h; j++) for (let i = 0; i < it.w; i++) m |= 1 << (y + j) * cols + x + i;
    return m;
  };
  const home = items.map(it => inside(it, it[shape]));
  const held = hold ? items.findIndex(i => i.id === hold.id) : -1;
  const out = home.slice();
  let start = 0, left = 0;
  if (held >= 0) {
    out[held] = inside(items[held], hold.at);
    start = mask(items[held], out[held]);
    if (home[held]) left = mask(items[held], home[held]) & ~start;
  }
  const slots = i => {
    const it = items[i], pushed = home[i] && mask(it, home[i]) & start, list = [];
    for (let y = 0; y + it.h <= rows; y++) for (let x = 0; x + it.w <= cols; x++) {
      const m = mask(it, [x, y]);
      const cost = !home[i] ? 0 : pushed && !(m & ~left) ? -1 : Math.abs(x - home[i][0]) + Math.abs(y - home[i][1]);
      list.push({ at: [x, y], m, cost });
    }
    return list.sort((a, b) => a.cost - b.cost);
  };
  const solve = (used, todo) => {
    const options = todo.map(slots);
    let budget = 20000;
    const step = (used, k) => {
      if (k === todo.length) return true;
      for (const { at, m } of options[k]) {
        if (used & m) continue;
        if (--budget < 0) return false;
        out[todo[k]] = at;
        if (step(used | m, k + 1)) return true;
      }
      return false;
    };
    return step(used, 0);
  };
  let used = start;
  const todo = [], rest = items.map((_, i) => i).filter(i => i !== held);
  for (const i of rest) {
    const m = home[i] && mask(items[i], home[i]);
    if (!m || used & m) todo.push(i); else used |= m;
  }
  if (solve(used, todo)) return out;
  // Too fragmented to leave the others alone: let everything move, largest first.
  return solve(start, rest.sort((a, b) => items[b].w * items[b].h - items[a].w * items[a].h)) ? out : null;
}

// Slides tiles from where they are now to wherever `mutate` puts them; new ones pop in.
export function flip(root, mutate, skip) {
  const tiles = () => [...root.querySelectorAll('.tile')].filter(t => t.dataset.id !== skip);
  const old = new Map(tiles().map(t => [t.dataset.id, t.getBoundingClientRect()]));
  mutate();
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const now = tiles();
  if (!now.some(t => old.has(t.dataset.id))) return; // another page
  now.forEach(t => t.getAnimations().forEach(a => a.id === 'flip' && a.cancel()));
  const rects = now.map(t => t.getBoundingClientRect());
  now.forEach((t, i) => {
    const a = old.get(t.dataset.id), b = rects[i], opt = { id: 'flip', duration: 280, easing: 'cubic-bezier(.2, .9, .25, 1.12)' };
    if (!a) t.animate([{ transform: 'scale(.6)', opacity: 0 }, {}], opt);
    else if (Math.abs(a.x - b.x) + Math.abs(a.y - b.y) + Math.abs(a.width - b.width) + Math.abs(a.height - b.height) > 1)
      t.animate([{ transformOrigin: '0 0', transform: `translate(${a.x - b.x}px, ${a.y - b.y}px) scale(${a.width / b.width}, ${a.height / b.height})` }, { transformOrigin: '0 0', transform: 'none' }], opt);
  });
}

const TYPE_ICON = { mic: 'mic', vol: 'volume', mail: 'mail', mini: 'server', media: 'play', folder: 'folder' };
const meter = (k, name) => `<span class="meter" data-m="${k}"><span>${name}</span><i><b></b></i><em></em></span>`;
const inner = {
  key: it => `<span class="ic">${icon(it.icon)}</span><span class="lb">${esc(it.label)}</span>`,
  mic: () => `<span class="ic on">${icon('mic')}</span><span class="ic off">${icon('micOff')}</span><span class="lb" data-mic></span>`,
  link: it => `<span class="ic">${icon(it.icon)}</span><i class="dot"></i><span class="lb">${esc(it.label)}<small></small></span>`,
  folder: (it, pages) => `<span class="peek">${(pages[it.page]?.items || []).slice(0, 4).map(c =>
    `<i>${icon(TYPE_ICON[c.type] || c.icon)}</i>`).join('')}</span><span class="lb">${esc(it.label)}</span>`,
  vol: () => `<span class="fill"></span><span class="ic">${icon('volume')}</span><span class="lb" data-vol></span>`,
  mini: it => `<span class="hd" data-machine="${esc(it.machine ?? '')}">${icon('server')}${esc(it.label)}</span>${meter('cpu', 'CPU')}${meter('ram', 'RAM')}${meter('swap', 'Swap')}<span class="ft"></span>`,
  mail: it => `<span class="hd">${icon('mail')}${esc(it.label)}<em></em></span>${'<span class="row"></span>'.repeat(3)}`,
  media: (it, _, edit) => {
    const t = edit ? 'span' : 'button';
    return `<${t} data-media="prev" aria-label="${tr('Bài trước')}">${icon('prev')}</${t}><${t} data-media="toggle" aria-label="${tr('Phát hoặc tạm dừng')}"><span class="p1">${icon('play')}</span><span class="p2">${icon('pause')}</span></${t}><${t} data-media="next" aria-label="${tr('Bài sau')}">${icon('next')}</${t}>`;
  },
};

const cell = (shape, [x, y]) => `--${shape}x:${x + 1};--${shape}y:${y + 1};`;
export function renderGrid(root, pages, pageId, edit = false) {
  const { items } = pages[pageId], l = arrange(items, 'l'), p = arrange(items, 'p');
  const free = edit ? 24 - items.reduce((n, i) => n + i.w * i.h, 0) : 0;
  flip(root, () => { root.innerHTML = items.map((it, i) => {
    const tag = edit || it.type === 'vol' || it.type === 'media' ? 'div' : 'button';
    const role = edit ? `role="button" tabindex="0" draggable="true" aria-label="${tr`Sửa ${esc(it.label)}`}"`
      : it.type === 'vol' ? `role="slider" tabindex="0" aria-label="${tr('Âm lượng')}" aria-valuemin="0" aria-valuemax="100"` : '';
    const color = (COLORS[it.color] || COLORS.white)[1];
    return `<${tag} class="tile t-${it.type}${it.type === 'link' ? ' t-key' : ''}" data-id="${esc(it.id)}" ${role} style="--w:${+it.w};--h:${+it.h};${l ? cell('l', l[i]) : ''}${p ? cell('p', p[i]) : ''}--c:${color}">${inner[it.type](it, pages, edit)}</${tag}>`;
  }).join('') + '<span class="cell"></span>'.repeat(Math.max(0, free)); });
  paint(root);
}

export function paint(root) {
  root.querySelectorAll('.t-mic').forEach(t => {
    t.classList.toggle('muted', live.muted === true);
    t.querySelector('[data-mic]').textContent = live.muted === undefined ? tr('Chưa kết nối') : live.muted === null ? tr('Không có mic') : live.muted ? tr('Đã tắt mic') : tr('Mic đang bật');
  });
  root.querySelectorAll('.t-vol').forEach(t => {
    t.style.setProperty('--v', (live.vol ?? 0) / 100);
    t.querySelector('[data-vol]').textContent = live.vol ?? '--';
    if (t.getAttribute('role') === 'slider') t.setAttribute('aria-valuenow', live.vol ?? 0);
  });
  root.querySelectorAll('.t-mail').forEach(t => {
    const note = mailNote();
    t.querySelector('em').classList.toggle('warn', mail.bad > 0);
    t.querySelector('em').textContent = mail.state === 'offline' ? tr('Mất mạng') : mail.unread ? tr`${mail.unread} chưa đọc` : '';
    t.querySelectorAll('.row').forEach((r, i) => {
      const m = mail.list[i];
      r.innerHTML = m ? `<b>${esc(m.from)}</b><small>${esc(m.subject || tr('(không có tiêu đề)'))}</small>` : i === 0 && note ? `<small class="say">${esc(note)}</small>` : '';
    });
  });
  root.querySelectorAll('.t-media').forEach(t => t.classList.toggle('playing', live.playing));
  root.querySelectorAll('.t-link').forEach(t => {
    const l = links[t.dataset.id];
    t.classList.toggle('up', !!l?.ok); t.classList.toggle('down', l?.ok === false);
    t.querySelector('small').textContent = t.classList.contains('arm') ? tr('Chạm lần nữa để gửi') : said(l?.text) ?? '';
  });
  root.querySelectorAll('.t-mini').forEach(t => {
    const m = machineOf(t.querySelector('.hd').dataset.machine), f = t.querySelector('.ft');
    t.querySelectorAll('.meter').forEach(e => {
      const v = m?.[e.dataset.m];
      e.style.setProperty('--v', (v ?? 0) / 100);
      e.classList.toggle('high', v >= 85);
      e.querySelector('em').textContent = v == null ? '–' : `${Math.round(v)}%`;
    });
    f.textContent = machineNote(m);
    f.classList.toggle('warn', m?.state === 'offline' || !!m?.services.some(s => !s.ok));
  });
}
