import test from "node:test";
import assert from "node:assert/strict";
import {deliveryPrice as quote} from "../lib/delivery-price.ts";

test("Tarifas de domicilio por sede", () => {
  const settings = {default_fee:"2000",fee_per_km:"1500",free_delivery_from:"50000"};
  const price = (fee_mode, input="", subtotal=10000, zone) => quote({...settings,fee_mode},subtotal,input,zone);
  assert.equal(price("DISTANCE","2.5"),5750);
  assert.equal(price("DISTANCE",""),null);
  assert.equal(price("FIXED"),2000);
  assert.equal(price("ZONE"),2000);
  assert.equal(price("ZONE","",10000,{fee:"3000",min_order:"5000",free_from:null}),3000);
  assert.equal(price("ZONE","",10000,{fee:"3000",min_order:"15000"}),null);
  assert.equal(price("MANUAL","0"),0);
  assert.equal(price("MANUAL","-1"),null);
  assert.equal(price("DISTANCE","",50000),0);
});
