import {test} from "node:test";
import assert from "node:assert/strict";
import { shiftAction } from "./shift-action.ts";

test("sin turno se pide apertura y nunca se permite cobrar por error de conexión",()=>{
  assert.equal(shiftAction("directa",false,0,true),"open");
  assert.equal(shiftAction("directa",false,1,false),"blocked");
  assert.equal(shiftAction("directa",true,1,true),"pay");
  assert.equal(shiftAction("directa",undefined,0,true),"retry");
});
test("mesas permite una sola caja compartida, sin elegir una caja al azar",()=>{
  assert.equal(shiftAction("mesas",false,1,false),"pay");
  assert.equal(shiftAction("mesas",false,2,false),"blocked");
  assert.equal(shiftAction("mesas",false,0,true),"open");
});
