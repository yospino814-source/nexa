"use client";

import Link from "next/link";
import { ChevronRight } from "lucide-react";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { useApi } from "@/lib/api/use-api";
import { api } from "@/lib/api";

export function PendingCard({ lowStockCount }: { lowStockCount: number }) {
  const currentBranch = useCurrentBranch();
  const can = useSession((s) => s.can);
  const branchId = currentBranch?.id;

  const canRefund = can("pos:refund");
  const canAdjustApprove = can("inventory:adjust_approve");

  const {
    data: refunds,
    loading: loadingRefunds,
    error: errorRefunds,
  } = useApi(
    () => (canRefund && branchId ? api.refunds.list(branchId, "PENDIENTE") : Promise.resolve([])),
    `pending-refunds-${branchId}`,
  );

  const {
    data: adjustments,
    loading: loadingAdjustments,
    error: errorAdjustments,
  } = useApi(
    () =>
      canAdjustApprove && branchId
        ? api.inventory.adjustments.list({ branch_id: branchId })
        : Promise.resolve([]),
    `pending-adjustments-${branchId}`,
  );

  const isStillLoading = (canRefund && loadingRefunds) || (canAdjustApprove && loadingAdjustments);
  if (isStillLoading) {
    return null;
  }

  const refundCount =
    canRefund && !errorRefunds && Array.isArray(refunds) ? refunds.length : 0;
  const pendingAdjustmentsCount =
    canAdjustApprove && !errorAdjustments && Array.isArray(adjustments)
      ? adjustments.filter((a) => a.status === "PENDIENTE" && a.branch_id === branchId).length
      : 0;

  const items = [
    {
      show: canRefund && refundCount > 0,
      count: refundCount,
      text: "Devoluciones por aprobar",
      href: "/ordenes/devoluciones",
    },
    {
      show: canAdjustApprove && pendingAdjustmentsCount > 0,
      count: pendingAdjustmentsCount,
      text: "Ajustes de inventario por aprobar",
      href: "/inventario/ajustes",
    },
    {
      show: lowStockCount > 0,
      count: lowStockCount,
      text: "Productos con stock bajo",
      href: "/inventario",
    },
  ].filter((item) => item.show);

  return (
    <section className="rounded-2xl border border-slate-200/60 bg-white p-6 shadow-sm">
      <h2 className="text-lg font-semibold">Pendientes de hoy</h2>
      {items.length === 0 ? (
        <p className="mt-2 text-sm text-slate-500">Todo al día.</p>
      ) : (
        <div className="mt-4 divide-y divide-slate-100">
          {items.map((item) => (
            <Link
              key={item.href}
              href={item.href}
              className="flex items-center justify-between py-3 transition hover:bg-slate-50 rounded-xl px-2 -mx-2"
            >
              <div className="flex items-center gap-3">
                <span className="flex size-7 items-center justify-center rounded-full bg-slate-100 text-xs font-bold text-slate-700">
                  {item.count}
                </span>
                <span className="text-sm font-medium text-slate-800">{item.text}</span>
              </div>
              <ChevronRight className="size-4 text-slate-400" />
            </Link>
          ))}
        </div>
      )}
    </section>
  );
}
