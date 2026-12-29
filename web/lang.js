// The text in the code is Vietnamese and is the key. When English is chosen, the PC puts web/en.json in the page as `EN`.
const EN = globalThis.EN && new Map(Object.entries(globalThis.EN));
export const LOCALE = EN ? 'en-GB' : 'vi'; // en-GB for the 24-hour clock
const fill = (text, values) => { let i = 0; return text.replace(/\{\}/g, () => values[i++]); };

// tr('Đóng') or tr`Còn ${n} thư`, whose key is 'Còn {} thư'.
export function tr(text, ...values) {
  const key = Array.isArray(text) ? text.join('{}') : text;
  return fill(EN?.get(key) ?? key, values);
}

// Sentences that come finished from the PC. Translating them here lets one made before the switch follow it too.
const SENTENCES = EN && [...EN].filter(([vi]) => vi.includes('{}'))
  .map(([vi, en]) => [new RegExp(`^${vi.split('{}').map(s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('(.*)')}$`, 's'), en]);
export function said(text) {
  if (!EN || !text) return text;
  if (EN.has(text)) return EN.get(text);
  for (const [re, en] of SENTENCES) {
    const m = re.exec(text);
    if (m) return fill(en, m.slice(1).map(said));
  }
  return text;
}

// What is written in the HTML itself.
if (EN) {
  const all = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (all.nextNode()) { const n = all.currentNode, vi = n.data.trim(); if (EN.has(vi)) n.data = n.data.replace(vi, () => EN.get(vi)); }
  for (const k of ['aria-label', 'title', 'placeholder']) {
    document.body.querySelectorAll(`[${k}]`).forEach(e => e.setAttribute(k, tr(e.getAttribute(k))));
  }
  document.title = tr(document.title);
}
