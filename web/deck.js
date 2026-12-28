// Shared by the deck (index.html) and the PC editor (pc.html).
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
export const PICKABLE = { key: 'Bàn phím', windows: 'Cửa sổ', headphones: 'Tai nghe', camera: 'Chụp màn hình', desktop: 'Màn hình', lock: 'Khóa', record: 'Quay', game: 'Game', work: 'Công việc', folder: 'Folder', browser: 'Web', code: 'Code', copy: 'Copy', star: 'Ngôi sao', mic: 'Mic', volume: 'Loa' };
export const COLORS = { white: ['Trắng', '#ffffff'], red: ['Đỏ', '#ff7a72'], orange: ['Cam', '#ffb340'], yellow: ['Vàng', '#ffe066'], green: ['Xanh lá', '#5de07f'], cyan: ['Xanh dương', '#7fdcff'] };

export const icon = n => `<svg viewBox="0 0 24 24" aria-hidden="true">${ICONS[n] || ICONS.key}</svg>`;
export const esc = s => String(s).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);

// Sample data; the Rust service will supply these.
export const MAILS = [
  { from: 'Thầy hướng dẫn', subject: 'Góp ý chương 3', time: '21:02', body: 'Em xem lại phần thực nghiệm và gửi lại trước thứ Sáu.' },
  { from: 'Ngân hàng', subject: 'Sao kê tháng 12', time: '19:40', body: 'Sao kê tài khoản tháng 12 của bạn đã sẵn sàng.' },
  { from: 'GitHub', subject: 'Build thất bại trên main', time: '18:15', body: 'Bước test bị lỗi ở lần chạy gần nhất.' },
];
export const SERVICES = [
  { name: 'Bot Telegram', state: 'Đang chạy', ok: true },
  { name: 'Web chính', state: 'Đang chạy', ok: true },
  { name: 'API', state: '2 lỗi trong 1 giờ qua', ok: false },
];
// undefined = not connected yet, null = the PC has no such device. cpu, ram and swap are samples too.
export const live = { muted: undefined, vol: undefined, playing: false, cpu: 23, ram: 71, swap: 12 };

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

// Same row-major dense packing the browser's grid does, so the editor can refuse a layout that overflows.
export function packs(items, cols, rows) {
  const used = new Set();
  return items.every(({ w, h }) => {
    for (let y = 0; y + h <= rows; y++) for (let x = 0; x + w <= cols; x++) {
      const cells = [];
      for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) cells.push(`${x + i},${y + j}`);
      if (cells.some(c => used.has(c))) continue;
      cells.forEach(c => used.add(c));
      return true;
    }
    return false;
  });
}
export const fits = items => packs(items, 6, 4) && packs(items, 4, 6);

const TYPE_ICON = { mic: 'mic', vol: 'volume', mail: 'mail', mini: 'server', media: 'play', folder: 'folder' };
const meter = (k, name) => `<span class="meter" data-m="${k}"><span>${name}</span><i><b></b></i><em></em></span>`;
const inner = {
  key: it => `<span class="ic">${icon(it.icon)}</span><span class="lb">${esc(it.label)}</span>`,
  mic: () => `<span class="ic on">${icon('mic')}</span><span class="ic off">${icon('micOff')}</span><span class="lb" data-mic></span>`,
  folder: (it, pages) => `<span class="peek">${(pages[it.page]?.items || []).slice(0, 4).map(c =>
    `<i>${icon(TYPE_ICON[c.type] || c.icon)}</i>`).join('')}</span><span class="lb">${esc(it.label)}</span>`,
  vol: () => `<span class="fill"></span><span class="ic">${icon('volume')}</span><span class="lb" data-vol></span>`,
  mini: it => `<span class="hd">${icon('server')}${esc(it.label)}</span>${meter('cpu', 'CPU')}${meter('ram', 'RAM')}${meter('swap', 'Swap')}<span class="ft warn">Dữ liệu mẫu</span>`,
  mail: it => `<span class="hd">${icon('mail')}${esc(it.label)}<em>Mẫu</em></span>${MAILS.map(m =>
    `<span class="row"><b>${esc(m.from)}</b><small>${esc(m.subject)}</small></span>`).join('')}`,
  media: (it, _, edit) => {
    const t = edit ? 'span' : 'button';
    return `<${t} data-media="prev" aria-label="Bài trước">${icon('prev')}</${t}><${t} data-media="toggle" aria-label="Phát hoặc tạm dừng"><span class="p1">${icon('play')}</span><span class="p2">${icon('pause')}</span></${t}><${t} data-media="next" aria-label="Bài sau">${icon('next')}</${t}>`;
  },
};

export function renderGrid(root, pages, pageId, edit = false) {
  root.innerHTML = pages[pageId].items.map(it => {
    const tag = edit || it.type === 'vol' || it.type === 'media' ? 'div' : 'button';
    const role = edit ? `role="button" tabindex="0" draggable="true" aria-label="Sửa ${esc(it.label)}"`
      : it.type === 'vol' ? 'role="slider" tabindex="0" aria-label="Âm lượng" aria-valuemin="0" aria-valuemax="100"' : '';
    const color = (COLORS[it.color] || COLORS.white)[1];
    return `<${tag} class="tile t-${it.type}" data-id="${esc(it.id)}" ${role} style="grid-area:span ${+it.h}/span ${+it.w};--c:${color}">${inner[it.type](it, pages, edit)}</${tag}>`;
  }).join('');
  paint(root);
}

export function paint(root) {
  root.querySelectorAll('.t-mic').forEach(t => {
    t.classList.toggle('muted', live.muted === true);
    t.querySelector('[data-mic]').textContent = live.muted === undefined ? 'Chưa kết nối' : live.muted === null ? 'Không có mic' : live.muted ? 'Đã tắt mic' : 'Mic đang bật';
  });
  root.querySelectorAll('.t-vol').forEach(t => {
    t.style.setProperty('--v', (live.vol ?? 0) / 100);
    t.querySelector('[data-vol]').textContent = live.vol ?? '--';
    if (t.getAttribute('role') === 'slider') t.setAttribute('aria-valuenow', live.vol ?? 0);
  });
  root.querySelectorAll('.t-media').forEach(t => t.classList.toggle('playing', live.playing));
  root.querySelectorAll('.meter').forEach(m => {
    const v = live[m.dataset.m];
    m.style.setProperty('--v', v / 100);
    m.classList.toggle('high', v >= 85);
    m.querySelector('em').textContent = `${Math.round(v)}%`;
  });
}
