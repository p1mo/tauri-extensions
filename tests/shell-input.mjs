// Run with node --test tests/shell-input.mjs. No additional dependencies.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { setImmediate } from 'node:timers/promises';

test('a pending frame keeps its input scale and preserves press/release order', async () => {
  const html = readFileSync(new URL('../src/bridge/shell.html', import.meta.url), 'utf8');
  const handlers = {};
  const frame = {
    naturalWidth: 960, naturalHeight: 640,
    getBoundingClientRect: () => ({width:720, height:480, left:0, top:0}),
    addEventListener(name, fn) { handlers[name] = fn; },
    focus() {}, setPointerCapture() {}
  };
  const calls = [];
  let release;
  const first = new Promise(resolve => { release = resolve; });
  const window = {
    addEventListener() {},
    __TAURI_INTERNALS__: {
      invoke(_, args) {
        calls.push(args);
        if (calls.length === 1) return first;
      }
    }
  };
  const script = html.split('<script>')[1].split('</script>')[0];
  runInNewContext(script.replace('__WINDOW_ID__', '"home"'), {
    window, document: {getElementById: id => id === 'frame' ? frame : {}, querySelectorAll: () => []},
    fetch: async url => ({json: async () => url.startsWith('/regions') ? [] : {cursor:0, events:[]}}),
    console, setTimeout() {}, addEventListener() {}, encodeURIComponent
  });
  await handlers.load();
  frame.naturalWidth = frame.naturalHeight = 0;
  const ev = {pointerId:1, button:0, isPrimary:true, clientX:360, clientY:232.5, preventDefault() {}};
  handlers.pointerdown(ev);
  handlers.pointermove(ev);
  handlers.pointermove({...ev,clientX:375});
  handlers.pointerup(ev);
  assert.equal(calls.length, 1);
  release();
  await setImmediate();
  assert.deepEqual(calls.map(c => [c.phase,c.x,c.y]), [
    ['down',480,310], ['move',500,310], ['up',480,310]
  ]);
  handlers.pointerdown(ev);
  handlers.pointercancel(ev);
  await setImmediate();
  assert.deepEqual([calls.at(-1).x,calls.at(-1).y],[-1,-1]);
});
