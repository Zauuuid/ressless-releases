import { useEffect, type RefObject } from "react";
import gsap from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";

if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
  gsap.registerPlugin(ScrollTrigger);
}

/**
 * GSAP + ScrollTrigger reveal for `.gsap-reveal` cards inside a scrollable
 * desktop stage, automatically respecting `prefers-reduced-motion` and `reducedMotion`.
 */
export function useScrollReveal(
  containerRef: RefObject<HTMLElement | null>,
  triggerKey: string,
  reducedMotion: boolean,
) {
  useEffect(() => {
    const container = containerRef.current;
    if (
      !container ||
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
        const targets = container.querySelectorAll<HTMLElement>(".gsap-reveal");
        if (targets.length === 0) return;

        const allowMotion =
          Boolean(context.conditions?.allowMotion) && !reducedMotion;

        if (!allowMotion) {
          gsap.set(targets, { autoAlpha: 1, y: 0, clearProps: "transform" });
          return;
        }

        gsap.fromTo(
          targets,
          { autoAlpha: 0, y: 14 },
          {
            autoAlpha: 1,
            y: 0,
            duration: 0.34,
            stagger: 0.055,
            ease: "power2.out",
            clearProps: "transform",
          },
        );
      },
      container,
    );

    return () => {
      mm.revert();
    };
  }, [containerRef, triggerKey, reducedMotion]);
}
