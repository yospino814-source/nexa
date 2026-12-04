"use client";

import { useEffect, useMemo, useState } from "react";

import { NxDialog } from "@/components/nexa/nx";
import { api, friendlyError, type BranchAccess, type LocationRow, type StockLevel } from "@/lib/api";
import { formatQty } from "@/lib/format";

/** Traslado de unidades a otra ubicación o sucursal del negocio (F2.8). */
export function TransferDialog({
  item,
  from,
  destinations,
  onClose,
  onSaved,
}: {
  item: StockLevel | null;
  from: BranchAccess;
  /** Sucursales donde el usuario administra inventario (sin la actual). */
  destinations: BranchAccess[];
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const allBranches = useMemo(() => [from, ...destinations], [from, destinations]);
  const [branchLocations, setBranchLocations] = useState<Record<string, LocationRow[]>>({});
  const [loadingLocations, setLoadingLocations] = useState(true);

  const [fromLocId, setFromLocId] = useState("");
  const [toLocId, setToLocId] = useState("");
  const [qty, setQty] = useState("");
  const [notes, setNotes] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let isSubscribed = true;

    Promise.all(
      allBranches.map((b) =>
        api.locations
          .list(b.id)
          .then((locs) => ({ bId: b.id, locs }))
          .catch(() => ({ bId: b.id, locs: [] })),
      ),
    ).then((results) => {
      if (!isSubscribed) return;
      const map: Record<string, LocationRow[]> = {};
      for (const r of results) {
        map[r.bId] = r.locs;
      }
      setBranchLocations(map);

      const fromLocs = map[from.id] ?? [];
      const defFrom = fromLocs.find((l) => l.is_default && l.active)?.id ?? fromLocs[0]?.id ?? "";
      setFromLocId(defFrom);

      // Buscar otra ubicación en la misma sucursal o en otra
      const otherLoc =
        fromLocs.find((l) => l.id !== defFrom && l.active)?.id ??
        (destinations[0]
          ? (map[destinations[0].id]?.find((l) => l.is_default && l.active)?.id ??
            map[destinations[0].id]?.[0]?.id)
          : "");
      setToLocId(otherLoc ?? "");
      setLoadingLocations(false);
    });

    return () => {
      isSubscribed = false;
    };
  }, [allBranches, from.id, destinations]);

  const [lastItem, setLastItem] = useState(item?.product_id);
  if (item?.product_id !== lastItem) {
    setLastItem(item?.product_id);
    setQty("");
    setNotes("");
    setError(null);
  }

  const n = Number(qty.replace(",", "."));
  const available = Number(item?.available ?? 0);
  const sameLocation = !!fromLocId && !!toLocId && fromLocId === toLocId;
  const valid = n > 0 && n <= available && !!fromLocId && !!toLocId && !sameLocation;

  // Encontrar nombres para mensaje
  let toLocName = "destino";
  for (const b of allBranches) {
    const found = branchLocations[b.id]?.find((l) => l.id === toLocId);
    if (found) {
      toLocName = `${found.name} (${b.name})`;
      break;
    }
  }

  async function save() {
    if (!item || !valid || busy) return;
    setBusy(true);
    setError(null);
    try {
      await api.inventory.transfer({
        fromLocationId: fromLocId,
        toLocationId: toLocId,
        productId: item.product_id,
        qty: String(n),
        cause: notes.trim() || `Traslado a ${toLocName}`,
      });
      onSaved(`${formatQty(n)} × ${item.name} trasladadas a ${toLocName}`);
      onClose();
    } catch (e) {
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  }

  const fromBranchLocations = (branchLocations[from.id] ?? []).filter((l) => l.active);

  return (
    <NxDialog
      open={!!item}
      title="Trasladar existencias"
      onClose={onClose}
      onSubmit={save}
      submitLabel="Trasladar"
      busy={busy}
      submitDisabled={!valid || loadingLocations}
    >
      {item && (
        <>
          <p>
            {item.name} · disponible en {from.name}: <b>{formatQty(available)}</b>
          </p>

          {loadingLocations ? (
            <p role="status">Cargando bodegas…</p>
          ) : (
            <>
              <label>
                Ubicación de origen ({from.name})
                <select value={fromLocId} onChange={(e) => setFromLocId(e.target.value)}>
                  {fromBranchLocations.map((l) => (
                    <option key={l.id} value={l.id}>
                      {l.name} {l.is_default ? "(Principal)" : ""}
                    </option>
                  ))}
                </select>
              </label>

              <label>
                Ubicación de destino
                <select value={toLocId} onChange={(e) => setToLocId(e.target.value)}>
                  {allBranches.map((b) => {
                    const locs = (branchLocations[b.id] ?? []).filter((l) => l.active);
                    if (locs.length === 0) return null;
                    return (
                      <optgroup key={b.id} label={`Sucursal: ${b.name}`}>
                        {locs.map((l) => (
                          <option key={l.id} value={l.id}>
                            {l.name} {l.is_default ? "(Principal)" : ""}
                          </option>
                        ))}
                      </optgroup>
                    );
                  })}
                </select>
                {sameLocation && <span className="mxerror">La bodega de origen y la de destino deben ser distintas.</span>}
              </label>

              <label>
                Unidades a trasladar
                <input
                  autoFocus
                  inputMode="decimal"
                  value={qty}
                  onChange={(e) => setQty(e.target.value.replace(/[^\d,.]/g, ""))}
                  placeholder="0"
                  required
                />
                {n > available && <span className="mxerror">Supera lo disponible.</span>}
              </label>

              <label>
                Nota u observación (opcional)
                <input
                  value={notes}
                  onChange={(e) => setNotes(e.target.value)}
                  placeholder="Ej.: quién lo lleva, remisión, motivo…"
                />
              </label>
            </>
          )}

          {error && (
            <p className="mxerror" role="alert">
              {error}
            </p>
          )}
        </>
      )}
    </NxDialog>
  );
}
