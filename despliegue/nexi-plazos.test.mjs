// Static configuration checks. Rust unit tests cover the runtime budget functions.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = path => readFileSync(new URL('../'+path,import.meta.url),'utf8');
const remote = read('backend/src/assistant/remote.rs');
const chat = read('nexi/src/chat.rs');
const seconds = (src,name) => Number(src.match(new RegExp(name+': Duration = Duration::from_secs\\((\\d+)\\)'))[1]);
const globalLimit = seconds(read('backend/src/main.rs'),'REQUEST_TIMEOUT');
const window = seconds(remote,'CHAT_WINDOW');
const margin = seconds(remote,'RESPONSE_MARGIN');

test('el chat deja margen para el 504 y ambos servicios comparten la cabecera',()=>{
  assert.ok(margin > 0 && margin < window && window < globalLimit);
  assert.match(remote,/\.header\("x-nexi-budget-ms"/);
  assert.match(chat,/\.get\("x-nexi-budget-ms"\)/);
});

for (const [graph,model,expected] of [[0,16,'timeout'],[4,12,'timeout'],[2,3,'ok']]) {
  test('simulación de presupuesto con grafo de '+graph+' s y modelo de '+model+' s',()=>{
    const available=window-graph-margin;
    assert.equal(model<=available?'ok':'timeout',expected);
    assert.ok(graph+Math.min(model,available)<globalLimit);
  });
}
