// node tests/lang.mjs   Every Vietnamese text Deck shows has an English one with as many gaps, and none is forgotten.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';

const VI = /[\u00c0-\u00d6\u00d8-\u1ef9]/, read = f => readFileSync(new URL(`../${f}`, import.meta.url), 'utf8').replaceAll('\r', '');
const EN = JSON.parse(read('web/en.json')), used = new Set(), loose = [];

// Reads tr('...') and tr`...${any code}...` out of a script, and reports Vietnamese that is in neither.
function script(file, s) {
  for (let i = 0; i < s.length; i++) {
    if (s.startsWith("tr('", i)) { const end = s.indexOf("'", i + 4); used.add(s.slice(i + 4, end)); i = end; }
    else if (s.startsWith('tr`', i)) {
      let key = '', j = i + 3;
      while (s[j] !== '`') {
        if (s[j] !== '$') { key += s[j++]; continue; }
        const from = j += 2;
        for (let depth = 1; depth; j++) depth += (s[j] === '{') - (s[j] === '}');
        script(file, s.slice(from, j - 1)); key += '{}';
      }
      used.add(key); i = j;
    } else if (VI.test(s[i])) { loose.push(`${file}: ${s.slice(i - 20, i + 40)}`); i = s.indexOf('\n', i); if (i < 0) break; }
  }
}
const code = s => s.replace(/(^|\s)\/\/ .*$/gm, '');
script('deck.js', code(read('web/deck.js')));
for (const f of ['index.html', 'pc.html']) {
  const [html, js] = read(`web/${f}`).split('<script type="module">');
  script(f, code(js));
  for (const m of html.matchAll(/>([^<>]+)<|(?:aria-label|title|placeholder)="([^"]+)"/g)) { const text = (m[1] ?? m[2]).trim(); if (VI.test(text)) used.add(text); }
}
for (const f of readdirSync(new URL('../src/', import.meta.url))) {
  const s = code(read(`src/${f}`).split('#[cfg(test)]')[0]).replace(/eprintln!\(.*/g, ''); // the console is for developers
  for (const [, text] of s.matchAll(/"((?:[^"\\\n]|\\.)*)"/g)) if (VI.test(text)) used.add(text.replace(/\{[^}]*\}/g, '{}').replaceAll('\\"', '"'));
}
for (const p of Object.values(JSON.parse(read('web/default.json')))) for (const n of [p.name, ...p.items.map(i => i.label)]) if (!['Mic', 'Game', 'Gmail', 'Terminal'].includes(n)) used.add(n);

const gaps = s => s.split('{}').length;
if (process.argv[2] === 'list') console.log([...used].filter(k => !EN[k]).join('\n'));
else {
  assert.deepEqual(loose, [], 'Vietnamese outside tr()');
  assert.deepEqual([...used].filter(k => !EN[k]), [], 'no English for these');
  for (const [vi, en] of Object.entries(EN)) {
    assert.equal(gaps(en), gaps(vi), vi);
    assert.ok(!VI.test(en) || vi === 'English', en);
    assert.ok(used.has(vi) || vi === 'English' || vi.startsWith('attachment'), `not used any more: ${vi}`);
  }
  console.log(`ok, ${used.size} texts`);
}
