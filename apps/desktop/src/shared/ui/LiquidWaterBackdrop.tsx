import { useEffect, useRef } from "react";
import gsap from "gsap";

interface LiquidWaterBackdropProps {
  reducedMotion: boolean;
}

/**
 * Integrated atmospheric backdrop tuned to Ressless's dark charcoal + muted forest green palette.
 * Uses restrained fluid pools with gentle GSAP pointer inertia and a structural vignette
 * so the background feels embedded in the shell without overpowering text legibility.
 */
export function LiquidWaterBackdrop({
  reducedMotion,
}: LiquidWaterBackdropProps) {
  const pool1Ref = useRef<HTMLDivElement>(null);
  const pool2Ref = useRef<HTMLDivElement>(null);
  const pool3Ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const p1 = pool1Ref.current;
    const p2 = pool2Ref.current;
    const p3 = pool3Ref.current;
    if (
      !p1 ||
      !p2 ||
      !p3 ||
      typeof window === "undefined" ||
      typeof window.matchMedia !== "function"
    ) {
      return;
    }

    const mm = gsap.matchMedia();

    mm.add(
      {
        allowMotion: "(prefers-reduced-motion: no-preference)",
      },
      (context) => {
        const allowMotion =
          Boolean(context.conditions?.allowMotion) && !reducedMotion;

        if (!allowMotion) {
          gsap.set([p1, p2, p3], { x: 0, y: 0, scale: 1 });
          return;
        }

        const x1 = gsap.quickTo(p1, "x", {
          duration: 1.2,
          ease: "power3.out",
        });
        const y1 = gsap.quickTo(p1, "y", {
          duration: 1.2,
          ease: "power3.out",
        });

        const x2 = gsap.quickTo(p2, "x", {
          duration: 1.8,
          ease: "power3.out",
        });
        const y2 = gsap.quickTo(p2, "y", {
          duration: 1.8,
          ease: "power3.out",
        });

        const x3 = gsap.quickTo(p3, "x", {
          duration: 2.5,
          ease: "power2.out",
        });
        const y3 = gsap.quickTo(p3, "y", {
          duration: 2.5,
          ease: "power2.out",
        });

        const onPointerMove = (e: PointerEvent) => {
          const w = Math.max(window.innerWidth, 1);
          const h = Math.max(window.innerHeight, 1);
          const nx = (e.clientX / w - 0.5) * 2;
          const ny = (e.clientY / h - 0.5) * 2;

          x1(nx * 96);
          y1(ny * 72);
          x2(nx * -72);
          y2(ny * 84);
          x3(nx * 48);
          y3(ny * -56);
        };

        window.addEventListener("pointermove", onPointerMove, {
          passive: true,
        });
        return () => {
          window.removeEventListener("pointermove", onPointerMove);
        };
      },
    );

    return () => {
      mm.revert();
    };
  }, [reducedMotion]);

  return (
    <div
      aria-hidden="true"
      className="pointer-events-none fixed inset-0 z-[var(--z-backdrop)] overflow-hidden"
    >
      {/* Subtle top-edge ambient sheen */}
      <div
        className="absolute inset-x-0 top-0 h-px opacity-50"
        style={{
          background:
            "linear-gradient(90deg, transparent 10%, rgba(107, 135, 113, 0.35) 50%, transparent 90%)",
        }}
      />

      {/* Restrained primary forest pool */}
      <div
        ref={pool1Ref}
        className="absolute left-[22%] top-[18%] h-[520px] w-[520px] -translate-x-1/2 -translate-y-1/2 rounded-full blur-[130px]"
        style={{
          background:
            "radial-gradient(circle, rgba(79, 108, 86, 0.22) 0%, rgba(42, 55, 44, 0.08) 45%, transparent 72%)",
        }}
      />

      {/* Deep charcoal-green counter-current pool */}
      <div
        ref={pool2Ref}
        className="absolute right-[18%] bottom-[16%] h-[480px] w-[480px] translate-x-1/2 translate-y-1/2 rounded-full blur-[140px]"
        style={{
          background:
            "radial-gradient(circle, rgba(58, 69, 61, 0.24) 0%, rgba(42, 55, 44, 0.08) 50%, transparent 74%)",
        }}
      />

      {/* Soft central depth gradient */}
      <div
        ref={pool3Ref}
        className="absolute left-1/2 top-[62%] h-[440px] w-[440px] -translate-x-1/2 -translate-y-1/2 rounded-full blur-[150px]"
        style={{
          background:
            "radial-gradient(circle, rgba(62, 82, 66, 0.16) 0%, transparent 70%)",
        }}
      />
    </div>
  );
}
