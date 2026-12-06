// Mock de domiciliarios para el modo demo.

import { ApiError } from "./client";
import type { Courier } from "./types";

export const mockCouriersData: Courier[] = [
  { id: "cou-1", name: "Carlos Méndez", phone: "3000000001", document_last4: "0001", vehicle: "MOTO", kind: "EMPLEADO", available: true },
  { id: "cou-2", name: "Julián Herrera", phone: "3000000002", document_last4: "0002", vehicle: "MOTO", kind: "INDEPENDIENTE", available: true },
];

export type CourierInput = Omit<Courier, "id">;

function check(input: CourierInput) {
  if (!input.name.trim()) throw new ApiError(422, "Escribí el nombre del domiciliario.", "VALIDATION");
  if (!/^\d{7,12}$/.test(input.phone.trim())) throw new ApiError(422, "El celular debe tener entre 7 y 12 números.", "VALIDATION");
}

export async function mockListCouriers(): Promise<Courier[]> {
  return structuredClone(mockCouriersData);
}

export async function mockCreateCourier(input: CourierInput): Promise<Courier> {
  check(input);
  const courier: Courier = { ...input, name: input.name.trim(), phone: input.phone.trim(), id: `cou-${Date.now()}` };
  mockCouriersData.push(courier);
  return structuredClone(courier);
}

export async function mockUpdateCourier(id: string, input: CourierInput): Promise<Courier> {
  check(input);
  const index = mockCouriersData.findIndex((c) => c.id === id);
  if (index < 0) throw new ApiError(404, "No encontramos ese domiciliario.");
  mockCouriersData[index] = { ...input, name: input.name.trim(), phone: input.phone.trim(), id };
  return structuredClone(mockCouriersData[index]);
}

export async function mockRemoveCourier(id: string): Promise<void> {
  const index = mockCouriersData.findIndex((c) => c.id === id);
  if (index < 0) throw new ApiError(404, "No encontramos ese domiciliario.");
  mockCouriersData.splice(index, 1);
}
