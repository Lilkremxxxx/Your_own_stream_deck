// node web/deck.test.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fits, packs, esc } from './deck.js';

for (const [id, p] of Object.entries(JSON.parse(readFileSync(new URL('default.json', import.meta.url))))) assert.ok(fits(p.items), `default page ${id} must fit`);
const one = { w: 1, h: 1 }, big = { w: 2, h: 2 };
assert.ok(fits(Array(24).fill(one)));
assert.ok(!fits(Array(25).fill(one)));
assert.ok(packs([big, one, one], 3, 2));
assert.ok(!packs([one, one, big], 3, 2), 'enough cells left but fragmented');
assert.equal(esc('<b>"'), '&#60;b&#62;&#34;');
console.log('ok');
