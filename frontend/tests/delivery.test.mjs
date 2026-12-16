import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
const read = path => readFileSync(new URL("../components/" + path + ".tsx", import.meta.url), "utf8");
for (const [screen, pattern] of [
  ["domicilios/dispatch-board-screen", /detail.cash_movements/],
  ["domicilios/dispatch-board-screen", /deliveryApi.registerSale/],
  ["domicilios/dispatch-board-screen", /<DialogTitle>.*cancelar/i],
  ["domicilios/zones-settings-screen", /updateZone\(editing/],
  ["domicilios/fleet-settlements-screen", /updateCourier\(editing/],
  ["domicilios/fleet-settlements-screen", /Cédula/],
  ["pedidos/couriers-panel", /deliveryApi.listCouriers/],
  ["auth/session-gate", /<InvitationCode/],
  ["auth/invitation-code", /api.invitations.redeem/],
]) test(screen + " " + pattern, () => assert.match(read(screen), pattern));
