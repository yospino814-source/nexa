import test from 'node:test';
import assert from 'node:assert/strict';
import {runInNewContext} from 'node:vm';
import flow from './soporte-redis.json' with { type: 'json' };

const node = name => flow.nodes.find(n => n.name === name).parameters;

// Evaluate the expressions from the sanitized fixture with a simulated Redis list.
function expression(value, input, origin) {
  const context = {$json:input, $:name=>{
    assert.equal(name,'data message extraction');
    return {item:{json:origin}};
  }};
  return runInNewContext(value.slice(3,-2), context, {timeout:500});
}

test('ráfaga ordenada, remitentes independientes y segunda lectura sin sender',()=>{
  const lists=new Map();
  const input=[['a','uno'],['b','otro'],['a','dos'],['a','tres']].map(([sender,final_message],i)=>({
    sender,final_message,message_id:String(i),data_time:new Date(0).toISOString(),
  }));
  for(const event of input) {
    const key=expression(node('Buffer').list,event,event);
    const list=lists.get(key)??[];
    list.push(expression(node('Buffer').messageData,event,event));
    lists.set(key,list);
  }
  const deliveries=[];
  for(const event of input) {
    const afterWait={message:lists.get(event.sender)};
    const key=expression(node('Get Buffer Data').key,afterWait,event);
    const message=lists.get(key);
    assert.ok(message);
    const {leftValue,rightValue}=node('Switch').rules.values[0].conditions.conditions[0];
    const data={message:{last:()=>message.at(-1)}};
    if(expression(leftValue,data,event)!==expression(rightValue,data,event)) continue;
    deliveries.push([key,expression(node('concatenar').assignments.assignments[0].value,{message},event)]);
  }
  assert.deepEqual(deliveries,[['b','otro'],['a','uno\ndos\ntres']]);
});

test('la lista vacía no se entrega al agente',()=>{
  const code=node('Validar lote').jsCode;
  for(const message of [null,undefined,[]]){
    assert.equal(runInNewContext('(()=>{'+code+'})()',{$json:{message}},{timeout:500}),null);
  }
});
test('la segunda lectura usa el origen aun cuando Redis solo devuelve message', () => {
  const key = node('Get Buffer Data').key;
  assert.equal(key, "={{ $('data message extraction').item.json.sender }}");
  assert.equal(node('Buffer').list, key);
});
test('solo ejecución manual, sin envíos, credenciales ni borrado', () => {
  assert.equal(flow.active, false);
  assert.ok(flow.nodes.some(n => n.type.endsWith('.manualTrigger')));
  for (const n of flow.nodes) {
    assert.ok(!n.credentials);
    assert.ok(['manualTrigger','code','redis','switch','wait','set'].includes(n.type.split('.').pop()));
    assert.notEqual(n.parameters.operation,'delete');
  }
});
