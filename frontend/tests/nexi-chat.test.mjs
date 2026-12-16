import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import ts from 'typescript';

// Execute the component's actual handlers with deterministic hook storage, without a DOM.
const source = readFileSync(new URL('../components/nexi/nexi-web-screen.tsx', import.meta.url),'utf8');
const handlers = source.slice(source.indexOf('const nextIdempotencyKey'), source.indexOf('  async function handleLinkWhatsapp'));
const render = ts.transpile(handlers.replace("export function","function") + `
  return {send,selectConv,startNew,activeId,messages,retryPrompt,error,thinking};
}
globalThis.render = typeof BranchChat === "function" ? BranchChat : NexiWebScreen;`, {target:ts.ScriptTarget.ES2022,jsx:ts.JsxEmit.React});

class ApiError extends Error {
  constructor(status,code){ super('internal'); Object.assign(this,{status,code}); }
}
function setup(overrides={}) {
  const keys=[], slots=[];
  let cursor=0;
  const branch={id:'demo'};
  const ctx=vm.createContext({
    ApiError, crypto, useCurrentBranch:()=>branch, useEffect:()=>{}, useCallback:f=>f,
    useRef:current=> slots[cursor++] ??= {current},
    useState(initial){
      const i=cursor++;
      if (!(i in slots)) slots[i]=initial;
      return [slots[i],v=>{slots[i]=typeof v==='function'?v(slots[i]):v;}];
    },
    nexiApi:{
      listMessages:async()=>[], listConversations:async()=>[], getUsage:async()=>null,
      sendMessage:async(id,p)=>{keys.push(p.idempotency_key); return {user_message:id,assistant_message:id};},
      ...overrides
    }
  });
  vm.runInContext(render,ctx);
  return {keys, view:()=>{cursor=0;return ctx.render({branch});}};
}
test('respuesta de A no aparece en B',async()=>{
  const p=Promise.withResolvers();
  const {view}=setup({sendMessage:()=>p.promise});
  await view().selectConv('A');
  const pending=view().send('hola');
  await view().selectConv('B');
  p.resolve({user_message:'A',assistant_message:'A'});
  await pending;
  assert.equal(view().messages.length,0);
});
test('dos historiales en orden inverso',async()=>{
  const p=Promise.withResolvers();
  const {view}=setup({listMessages:id=>id==='A'?p.promise:Promise.resolve(['B'])});
  const a=view().selectConv('A');
  await view().selectConv('B');
  p.resolve(['A']); await a;
  assert.equal(view().messages[0],'B');
});
test('crear tarde no cambia la selección',async()=>{
  const {view,keys}=setup({createConversation:async()=>({id:'A'})});
  const a=view().send('hola');
  await view().selectConv('B'); await a;
  assert.equal(view().activeId,'B');
  assert.equal(keys.length,0);
});
test('fallo de refresco no repite el envío',async()=>{
  const {view,keys}=setup({listConversations:async()=>{throw Error('refresh');}});
  await view().selectConv('A');
  await view().send('hola');
  assert.equal(view().retryPrompt,null);
  assert.equal(view().messages.length,2);
  assert.equal(keys.length,1);
});
test('doble clic, reintento y nuevo turno',async()=>{
  const calls=[];
  const {view}=setup({sendMessage:async(id,p)=>{
    calls.push(p.idempotency_key);
    if(calls.length===1) throw Error('timeout');
    return {user_message:id,assistant_message:id};
  }});
  await view().selectConv('A');
  const a=view();
  await Promise.all([a.send('hola'),a.send('hola')]);
  assert.equal(calls.length,1);
  await view().send('hola',view().retryPrompt);
  await view().send('hola');
  assert.equal(calls[0],calls[1]);
  assert.notEqual(calls[1],calls[2]);
});
for(const [status,code,expected] of [[503,'NEXI_PROVIDER_UNAVAILABLE',/proveedores/],[504,'NEXI_PROVIDER_TIMEOUT',/tiempo/],[503,undefined,/temporalmente/]]){
  test('mensaje seguro '+(code??status),async()=>{
    const {view}=setup({sendMessage:async()=>{throw new ApiError(status,code);}});
    await view().selectConv('A');
    await view().send('hola');
    assert.match(view().error,expected);
    assert.doesNotMatch(view().error,/API_KEY|internal/);
  });
}


