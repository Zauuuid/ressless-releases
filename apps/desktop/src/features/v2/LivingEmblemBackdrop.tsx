import markFull from "../../shared/brand/mark-full.svg";

/**
 * Home-page artwork: two soft lights and the official mark.
 * Movement is GPU-only and stops with reduced motion.
 */
export function LivingEmblemBackdrop() {
  return (
    <div
      className="pointer-events-none absolute inset-x-0 top-0 h-[420px] overflow-hidden select-none [mask-image:linear-gradient(#000_35%,transparent)]"
      aria-hidden="true"
      data-testid="v2-living-backdrop"
    >
      <div className="v2-gpu-drift-x absolute -top-24 end-[4%] h-72 w-[58%] rounded-full bg-primary/25 blur-[90px]" />
      <div className="v2-gpu-drift-y absolute top-24 end-[38%] h-52 w-[34%] rounded-full bg-[#3b5bdb]/25 blur-[90px]" />
      <img
        src={markFull}
        alt=""
        draggable={false}
        className="v2-gpu-drift-rot absolute top-10 end-[10%] h-[217px] w-[217px]"
      />
    </div>
  );
}
