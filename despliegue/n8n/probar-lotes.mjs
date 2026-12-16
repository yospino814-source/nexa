import {execFileSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';

const read = name => readFileSync(new URL(name, import.meta.url), 'utf8');
const sdk = read('piloto.sdk.ts');
assert.doesNotMatch(sdk, /n8n-nodes-base\.redis/);
assert.match(sdk, /"amount":2,"unit":"seconds"/);
const queries = [...sdk.matchAll(/"query":("(?:[^"\\]|\\.)*")/g)].map(m => JSON.parse(m[1]));
assert.equal(queries.length, 4);
const docker = (...args) => execFileSync('docker', args, {encoding:'utf8'}).trim();
const id = docker('run','-d','--rm','--network','none','-e','POSTGRES_HOST_AUTH_METHOD=trust','postgres:17');
try {
  docker('exec',id,'sh','-c','for i in $(seq 1 30); do pg_isready -h 127.0.0.1 -U postgres && exit 0; sleep 1; done; exit 1');
  const a = "'11111111-1111-4111-8111-111111111111'";
  const b = "'22222222-2222-4222-8222-222222222222'";
  const sql = [
    read('piloto.sql'),
    ...queries.map((q,i) => 'PREPARE p'+i+' AS '+q+';'),
    "EXECUTE p0("+a+",'uno','hola');",
    "EXECUTE p0("+a+",'dos','precios');",
    "EXECUTE p0("+b+",'uno','otra sesion');",
    "EXECUTE p0("+a+",'dos','duplicado');",
    "EXECUTE p1("+a+",'uno',1);",
    "EXECUTE p1("+a+",'dos',2);",
    "EXECUTE p1("+a+",'dos',2);",
    "EXECUTE p1("+b+",'uno',3);",
    "EXECUTE p2("+a+",'dos','consulta','respuesta',false,'[]',200);",
    "EXECUTE p2("+a+",'dos','consulta','repetida',false,'[]',200);",
    "EXECUTE p3("+a+",'dos',true);",
    "EXECUTE p0("+a+",'tres','nuevo');",
    "EXECUTE p1("+a+",'tres',5);",
    // A crashed before generating a response. B may have sent without confirmation.
    "EXECUTE p2("+b+",'uno','otra sesion','sin confirmar',false,'[]',200);",
    "EXECUTE p0("+a+",'cuatro','posterior');",
    "EXECUTE p1("+a+",'tres',5);",
    read('revisar-lotes.sql')
  ].join('\n');
  const rows = execFileSync('docker',['exec','-i',id,'psql','-XqAt','-U','postgres','-v','ON_ERROR_STOP=1'],{input:sql,encoding:'utf8'}).trim().split('\n');
  assert.deepEqual(rows.slice(0,9),[a.slice(1,-1)+'|uno|1',a.slice(1,-1)+'|dos|2',b.slice(1,-1)+'|uno|3','hola','precios|','otra sesion|','respuesta','200|f|[]',a.slice(1,-1)+'|tres|5']);
  assert.equal(rows.length,15);
  assert.equal(rows[9].split('|')[0],'nuevo');
  assert.deepEqual(JSON.parse(rows[9].split('|')[1]),[{seq:2,pregunta:'consulta',respuesta:'respuesta'}]);
  assert.deepEqual(rows.slice(10),[
    'sin confirmar',a.slice(1,-1)+'|cuatro|6',
    '3|conciliar_entrega|1','5|reservado_sin_respuesta|1','6|pendiente|1',
  ]);
  console.log('OK: lote ordenado, aislamiento, duplicados, reserva e historial');
} finally {
  docker('stop','-t','2',id);
}
