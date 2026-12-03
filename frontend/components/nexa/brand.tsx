import { cn } from "@/lib/utils";

/**
 * Logo oficial de NEXA (bolsa-N con check en gradiente coral/magenta/cian sobre carbón).
 * - `variant="mark"`: recorte del isotipo cuadrado para barras laterales y topbars.
 * - `variant="full"`: logo completo con el wordmark NEXA.
 */
export function BrandMark({
  withName = false,
  size = 36,
  dark = false,
  variant = "mark",
  className,
}: {
  withName?: boolean;
  size?: number;
  /** Nombre en blanco, para fondos oscuros. */
  dark?: boolean;
  variant?: "mark" | "full";
  className?: string;
}) {
  if (variant === "full") {
    return (
      <div className={cn("inline-flex items-center", className)}>
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img
          src="/brand/nexa-logo-v2.jpg"
          alt="NEXA"
          width={size}
          height={size}
          className="block shrink-0 bg-[#1B1F26] object-contain shadow-sm"
          style={{ width: size, height: size, borderRadius: Math.round(size * 0.22) }}
        />
      </div>
    );
  }

  return (
    <div className={cn("flex items-center gap-2.5", className)}>
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img
        src="/brand/nexa-logo-v2.jpg"
        alt={withName ? "" : "NEXA"}
        width={size}
        height={size}
        className="block shrink-0 bg-[#1B1F26] object-cover object-[50%_26%] shadow-sm ring-1 ring-white/10"
        style={{ width: size, height: size, borderRadius: Math.round(size * 0.28) }}
      />
      {withName && (
        <span
          className={cn(
            "text-[17px] font-extrabold tracking-[0.06em]",
            dark ? "text-white" : "text-slate-900",
          )}
        >
          NE
          <span className="bg-linear-to-br from-grad-pink via-grad-violet to-grad-cyan bg-clip-text text-transparent">
            X
          </span>
          A
        </span>
      )}
    </div>
  );
}
