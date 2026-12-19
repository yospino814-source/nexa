import { request } from "./client";

export type DeliveryJobStatus =
  | "CREATED"
  | "WAITING_FOR_ASSIGNMENT"
  | "ASSIGNED"
  | "ACCEPTED"
  | "PICKED_UP"
  | "IN_TRANSIT"
  | "ARRIVED"
  | "DELIVERED"
  | "DELIVERY_FAILED"
  | "RETURNING"
  | "RETURNED_TO_STORE"
  | "ON_HOLD"
  | "CANCELLED";

export type CourierPay = { fixed:string; percent:string };
export type DeliverySettings = {
  courier_pay: Record<string,CourierPay>;
  id: string;
  branch_id: string;
  enabled: boolean;
  dispatch_mode: "MANUAL" | "SUGGESTED" | "AUTOMATIC";
  fleet_mode: "OWN" | "EXTERNAL" | "MIXED";
  require_proof: "NONE" | "NOTE" | "OTP";
  max_open_deliveries: number;
  maps_origin: string;
  maps_daily_limit: number;
  fee_mode: "FIXED" | "DISTANCE" | "ZONE" | "MANUAL";
  fee_per_km: string;
  clear_free_delivery_from?: boolean;
  default_fee: string;
  free_delivery_from: string | null;
  opens_at: string;
  closes_at: string;
};

export type DeliveryZone = {
  id: string;
  branch_id: string;
  name: string;
  active: boolean;
  priority: number;
  fee: string;
  min_order: string;
  free_from: string | null;
  eta_min: number;
  eta_max: number;
  neighborhoods: string[];
};

export type DeliveryCourier = {
  courier_kind: "OWN"|"EXTERNAL";
  document_type: string|null;
  document_last4: string | null;
  id: string;
  user_id: string | null;
  display_name: string;
  phone: string | null;
  vehicle_type: "MOTORCYCLE" | "BICYCLE" | "CAR" | "WALKING" | "OTHER";
  vehicle_plate: string | null;
  commission_pct: string;
  commission_fixed: string;
  active: boolean;
  allowed_branch_ids: string[];
  shift_id: string | null;
  shift_status: "ACTIVE" | "PAUSED" | "CLOSED" | null;
  shift_started_at: string | null;
  active_jobs: number;
};

export type DeliveryJob = {
  id: string;
  branch_id: string;
  code: string;
  source_order_id: string | null;
  source_channel: "POS" | "WHATSAPP" | "PHONE" | "WEB" | "MANUAL";
  status: DeliveryJobStatus;
  delivery_type: "IMMEDIATE" | "SCHEDULED" | "PICKUP";
  customer_name: string;
  customer_phone: string | null;
  address_text: string;
  neighborhood: string | null;
  address_reference: string | null;
  zone_id: string | null;
  zone_name: string | null;
  order_total: string;
  delivery_fee: string;
  cod_expected: string;
  assigned_courier_id: string | null;
  assigned_courier_name: string | null;
  instructions: string | null;
  version: number;
  created_at: string;
  updated_at: string;
  delivered_at: string | null;
};

export type DeliveryStatusEvent = {
  id: string;
  from_status: string | null;
  to_status: string;
  actor_user_id: string | null;
  reason_code: string | null;
  note: string | null;
  occurred_at: string;
};

export type DeliveryProof = {
  id: string;
  proof_type: string;
  otp_verified: boolean | null;
  note: string | null;
  object_key: string | null;
  captured_at: string;
};

export type DeliveryCashMovement = {
  id: string;
  courier_id: string;
  delivery_job_id: string | null;
  movement_type: string;
  amount: string;
  reference: string | null;
  settlement_id: string | null;
  occurred_at: string;
};

export type DeliveryJobDetail = {
  job: DeliveryJob;
  events: DeliveryStatusEvent[];
  proofs: DeliveryProof[];
  cash_movements: DeliveryCashMovement[];
};

export type CourierRecommendation = {
  courier_id: string;
  display_name: string;
  vehicle_type: string;
  shift_status: string;
  active_jobs: number;
  max_open_deliveries: number;
  available: boolean;
};

export type SettlementPreview = {
  courier_id: string;
  courier_name: string;
  jobs_delivered: number;
  expected_cash: string;
  tips_total: string;
  commission_total: string;
  unsettled_movements: DeliveryCashMovement[];
};

export type DeliverySettlement = {
  id: string;
  branch_id: string;
  courier_id: string;
  courier_name: string;
  status: string;
  jobs_delivered: number;
  expected_cash: string;
  counted_cash: string;
  commission_total: string;
  tips_total: string;
  difference: string;
  note: string | null;
  closed_at: string;
};

export const deliveryApi = {
  inviteCourier:(id:string,branch_id:string)=>request<string>(`/v1/delivery/couriers/${id}/invite`,{method:"POST",body:JSON.stringify({branch_id})}),
  acceptCourier:(code:string)=>request<string>("/v1/delivery/accept",{method:"POST",body:JSON.stringify(code)}),
  distance: (branch_id:string, address:string) =>
    request<{km:string; minutes:number}>("/v1/delivery/distance", {
      method: "POST", body: JSON.stringify({branch_id,address}),
    }),
  getSettings: (branchId: string) =>
    request<DeliverySettings>(`/v1/delivery/settings?branch_id=${encodeURIComponent(branchId)}`),

  updateSettings: (payload: Partial<DeliverySettings> & { branch_id: string }) =>
    request<DeliverySettings>("/v1/delivery/settings", {
      method: "PUT",
      body: JSON.stringify(payload),
    }),

  listZones: (branchId: string) =>
    request<DeliveryZone[]>(`/v1/delivery/zones?branch_id=${encodeURIComponent(branchId)}`),

  createZone: (payload: {
    branch_id: string;
    name: string;
    fee: string;
    min_order?: string;
    free_from?: string | null;
    eta_min?: number;
    eta_max?: number;
    neighborhoods?: string[];
  }) =>
    request<DeliveryZone>("/v1/delivery/zones", {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  updateZone: (
    id: string,
    payload: {
      branch_id: string;
      name?: string;
      active?: boolean;
      fee?: string;
      min_order?: string;
      clear_free_from?: boolean;
      free_from?: string | null;
      eta_min?: number;
      eta_max?: number;
      neighborhoods?: string[];
    },
  ) =>
    request<DeliveryZone>(`/v1/delivery/zones/${id}`, {
      method: "PUT",
      body: JSON.stringify(payload),
    }),

  listCouriers: (branchId: string) =>
    request<DeliveryCourier[]>(`/v1/delivery/couriers?branch_id=${encodeURIComponent(branchId)}`),

  createCourier: (payload: {
    branch_id: string;
    display_name: string;
    phone?: string;
    document_last4?: string;
    courier_kind?:string;
    document_type?:string;
    document_number?:string;
    vehicle_type?: string;
    vehicle_plate?: string;
    commission_pct?: string;
    commission_fixed?: string;
    user_id?: string | null;
  }) =>
    request<DeliveryCourier>("/v1/delivery/couriers", {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  updateCourier: (
    id: string,
    payload: {
      branch_id: string;
      display_name?: string;
      phone?: string;
      document_last4?: string;
    courier_kind?:string;
    document_type?:string;
    document_number?:string;
      vehicle_type?: string;
      vehicle_plate?: string;
      commission_pct?: string;
      commission_fixed?: string;
      active?: boolean;
    },
  ) =>
    request<DeliveryCourier>(`/v1/delivery/couriers/${id}`, {
      method: "PUT",
      body: JSON.stringify(payload),
    }),

  manageShift: (
    courierId: string,
    payload: { branch_id: string; action: "START" | "PAUSE" | "RESUME" | "CLOSE"; reason?: string },
  ) =>
    request<{ id: string; status: string }>(`/v1/delivery/couriers/${courierId}/shift`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  listJobs: (branchId: string, status?: string) => {
    const qs = new URLSearchParams({ branch_id: branchId });
    if (status) qs.set("status", status);
    return request<DeliveryJob[]>(`/v1/delivery/jobs?${qs.toString()}`);
  },

  getJob: (id: string, branchId: string) =>
    request<DeliveryJobDetail>(
      `/v1/delivery/jobs/${id}?branch_id=${encodeURIComponent(branchId)}`,
    ),

  registerSale: (id: string, branchId: string, orderTax: string, feeTax?: string) =>
    request<DeliveryJob>(`/v1/delivery/jobs/${id}/sale`, {
      method: "POST",
      body: JSON.stringify({ branch_id: branchId, order_tax: orderTax, fee_tax: feeTax }),
    }),

  createJob: (payload: {
    distance_km?: string;
    manual_fee?: string;
    quoted_fee?: string;
    branch_id: string;
    source_channel?: string;
    delivery_type?: string;
    customer_name: string;
    customer_phone?: string;
    address_text: string;
    neighborhood?: string;
    address_reference?: string;
    zone_id?: string | null;
    order_total: string;
    cod_expected: string;
    instructions?: string;
    idempotency_key?: string;
  }) =>
    request<DeliveryJob>("/v1/delivery/jobs", {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  recommendations: (branchId: string) =>
    request<CourierRecommendation[]>(
      `/v1/delivery/dispatch/recommendations?branch_id=${encodeURIComponent(branchId)}`,
    ),

  assignJob: (
    jobId: string,
    payload: {
      branch_id: string;
      courier_id: string;
      mode?: "MANUAL" | "SUGGESTED" | "AUTOMATIC";
      note?: string;
      expected_version?: number;
    },
  ) =>
    request<DeliveryJob>(`/v1/delivery/jobs/${jobId}/assign`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  transitionJob: (
    jobId: string,
    payload: {
      branch_id: string;
      to_status: DeliveryJobStatus;
      reason_code?: string;
      note?: string;
      otp_code?: string;
      proof_note?: string;
      cash_collected?: string;
      change_given?: string;
      tip_collected?: string;
      expected_version?: number;
    },
  ) =>
    request<DeliveryJob>(`/v1/delivery/jobs/${jobId}/transition`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  myJobs: (branchId: string) =>
    request<{ courier: DeliveryCourier | null; jobs: DeliveryJob[] }>(
      `/v1/delivery/courier/me/jobs?branch_id=${encodeURIComponent(branchId)}`,
    ),

  settlementPreview: (courierId: string, branchId: string) =>
    request<SettlementPreview>(
      `/v1/delivery/couriers/${courierId}/settlement-preview?branch_id=${encodeURIComponent(branchId)}`,
    ),

  createSettlement: (payload: {
    branch_id: string;
    courier_id: string;
    counted_cash: string;
    note?: string;
    close_shift?: boolean;
  }) =>
    request<DeliverySettlement>("/v1/delivery/settlements", {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  listSettlements: (branchId: string) =>
    request<DeliverySettlement[]>(
      `/v1/delivery/settlements?branch_id=${encodeURIComponent(branchId)}`,
    ),
};
