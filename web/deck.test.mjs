// node web/deck.test.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { arrange, SHAPES, esc, machines, machineOf } from './deck.js';

// Places the tiles, checks that none overlap or stick out, and returns their cells by id.
let n = 0;
const tile = (w, h, l) => ({ id: String.fromCharCode(97 + n++ % 26), w, h, l });
function placed(items, shape = 'l', hold) {
  const cells = arrange(items, shape, hold), used = new Set(), [cols, rows] = SHAPES[shape];
  if (!cells) return null;
  items.forEach((it, i) => {
    for (let y = 0; y < it.h; y++) for (let x = 0; x < it.w; x++) {
      const [cx, cy] = [cells[i][0] + x, cells[i][1] + y], key = `${cx},${cy}`;
      assert.ok(cx >= 0 && cy >= 0 && cx < cols && cy < rows && !used.has(key), `bad cell ${key}`);
      used.add(key);
    }
  });
  return Object.fromEntries(items.map((it, i) => [it.id, cells[i].join()]));
}
for (const [id, p] of Object.entries(JSON.parse(readFileSync(new URL('default.json', import.meta.url))))) for (const s in SHAPES) assert.ok(placed(p.items, s), `default page ${id} must fit`);
const many = (count, w = 1, h = 1) => { n = 0; return Array.from({ length: count }, () => tile(w, h)); };
assert.ok(placed(many(24)));
assert.equal(placed(many(25)), null);
assert.equal(placed(many(7, 2, 2)), null);
n = 0;
assert.deepEqual(placed([tile(1, 1), tile(2, 2), tile(1, 1)]), { a: '0,0', b: '1,0', c: '3,0' }, 'old layouts without cells keep their order');
n = 0;
const some = [tile(1, 1, [0, 0]), tile(1, 1, [1, 0]), tile(2, 2, [3, 0])];
assert.deepEqual(placed(some, 'l', { id: 'a', at: [5, 3] }), { a: '5,3', b: '1,0', c: '3,0' }, 'gaps stay, nobody fills them');
assert.deepEqual(placed(some, 'l', { id: 'a', at: [1, 0] }), { a: '1,0', b: '0,0', c: '3,0' }, 'dropping on a tile swaps');
assert.deepEqual(placed(some, 'l', { id: 'c', at: [9, 9] }), { a: '0,0', b: '1,0', c: '4,2' }, 'a drop outside is pulled in');
const full = JSON.parse(readFileSync(new URL('default.json', import.meta.url))).home.items;
for (const s in SHAPES) {
  arrange(full, s).forEach((at, i) => { full[i][s] = at; });
  for (const it of full) for (let y = 0; y < 6; y++) for (let x = 0; x < 6; x++) {
    const t0 = performance.now(), cells = placed(full, s, { id: it.id, at: [x, y] });
    assert.ok(cells, `a full page still lets ${it.id} go to ${x},${y} (${s})`);
    assert.ok(performance.now() - t0 < 100, 'fast enough to follow a finger');
  }
}
assert.equal(esc('<b>"'), '&#60;b&#62;&#34;');
machines.list = [{ id: 'pc' }, { id: 'a' }, { id: 'b' }];
assert.deepEqual([machineOf('pc'), machineOf('b'), machineOf(''), machineOf('gone')].map(m => m?.id), ['pc', 'b', 'a', undefined]);
console.log('ok');
