import { useEffect, useRef, useState } from "react";
import { motion } from "framer-motion";
import { RotateCcw } from "lucide-react";
import type { LocaleMessages } from "../../i18n/types";
import { ResslessMark } from "../../shared/brand/ResslessMark";
import { Button } from "../../shared/ui/Button";
import { V2Notice } from "./V2Ui";

export interface HybridSplashProps {
  copy: LocaleMessages;
  reducedMotion: boolean;
  isReady: boolean;
  initError?: string | null;
  onRetryInit?: () => void;
  minDurationMs?: number;
  onComplete: () => void;
}

type SplashPhase = "intro" | "holding" | "outro";

export function HybridSplash({
  copy,
  reducedMotion,
  isReady,
  initError = null,
  onRetryInit,
  minDurationMs = 3000,
  onComplete,
}: HybridSplashProps) {
  const [phase, setPhase] = useState<SplashPhase>("intro");
  const [progress, setProgress] = useState<number>(0);
  const [minElapsed, setMinElapsed] = useState<boolean>(false);
  const completedRef = useRef(false);
  const isAr = copy.dir === "rtl";

  // Phase 1: Mandatory minimum duration (0 -> minDurationMs, 0% -> 90%)
  useEffect(() => {
    const startTime = Date.now();
    const duration = Math.max(0, minDurationMs);

    if (duration === 0) {
      setProgress(90);
      setMinElapsed(true);
      return;
    }

    const interval = window.setInterval(() => {
      const elapsed = Date.now() - startTime;
      if (elapsed >= duration) {
        setProgress((prev) => (prev < 90 ? 90 : prev));
        setMinElapsed(true);
        window.clearInterval(interval);
        return;
      }
      const next = Math.min(90, Math.round((elapsed / duration) * 90));
      setProgress(next);
    }, 50);

    return () => {
      window.clearInterval(interval);
    };
  }, [minDurationMs]);

  // Phase 2 (holding at 90% if !isReady) & Phase 3 (outro -> 100% -> onComplete)
  useEffect(() => {
    if (!minElapsed) {
      setPhase("intro");
      return;
    }

    if (!isReady || initError) {
      setPhase("holding");
      setProgress(90);
      return;
    }

    setPhase("outro");
    setProgress(100);

    const exitTimer = window.setTimeout(
      () => {
        if (!completedRef.current) {
          completedRef.current = true;
          onComplete();
        }
      },
      reducedMotion ? 50 : 380,
    );

    return () => {
      window.clearTimeout(exitTimer);
    };
  }, [minElapsed, isReady, initError, reducedMotion, onComplete]);

  const handleManualSkip = () => {
    if (!isReady || !minElapsed || initError || completedRef.current) return;
    completedRef.current = true;
    onComplete();
  };

  return (
    <motion.div
      initial={false}
      animate={
        phase === "outro" && !reducedMotion
          ? { opacity: 0, scale: 0.98 }
          : { opacity: 1, scale: 1 }
      }
      transition={{ duration: 0.36, ease: [0.2, 0.8, 0.2, 1] }}
      className="relative flex h-full w-full flex-col items-center justify-center px-6 select-none"
      data-testid="v2-hybrid-splash"
      data-phase={phase}
    >
      {/* Orbiting Liquid Glass Glacier Blue rings */}
      <div className="relative flex h-44 w-44 items-center justify-center">
        <motion.div
          animate={reducedMotion ? undefined : { rotate: 360 }}
          transition={{ duration: 14, repeat: Infinity, ease: "linear" }}
          className="absolute inset-0 rounded-full border border-dashed border-ring/50"
          aria-hidden="true"
        />
        <motion.div
          animate={reducedMotion ? undefined : { rotate: -360 }}
          transition={{ duration: 22, repeat: Infinity, ease: "linear" }}
          className="absolute inset-4 rounded-full border border-ice/20"
          aria-hidden="true"
        />
        <motion.div
          initial={reducedMotion ? false : { scale: 0.9, opacity: 0 }}
          animate={{ scale: 1, opacity: 1 }}
          transition={{ duration: 0.45, ease: [0.2, 0.8, 0.2, 1] }}
        >
          <ResslessMark size="xl" />
        </motion.div>
      </div>

      {/* Minimal Wordmark */}
      <motion.h1
        initial={reducedMotion ? false : { y: 8, opacity: 0 }}
        animate={{ y: 0, opacity: 1 }}
        transition={{ duration: 0.4, delay: 0.1 }}
        className="font-display mt-5 text-4xl font-medium tracking-tight text-foreground"
      >
        RessLess
      </motion.h1>

      {/* Sleek thin Liquid Glass progress bar */}
      <div className="mt-6 h-1.5 w-64 overflow-hidden rounded-full bg-fill-strong">
        <div
          className="h-full rounded-full bg-gradient-to-r from-primary to-ring transition-[width] duration-200 ease-out"
          style={{ width: `${progress}%` }}
        />
      </div>

      {/* Status / Holding / Error line */}
      {initError ? (
        <div className="mt-5 max-w-lg">
          <V2Notice
            tone="danger"
            actions={
              onRetryInit && (
                <Button
                  size="sm"
                  onClick={onRetryInit}
                  leftIcon={
                    <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
                  }
                >
                  {isAr ? "إعادة المحاولة" : "Retry"}
                </Button>
              )
            }
          >
            <strong className="block font-medium">
              {isAr
                ? "تعذّر تشغيل نواة التطبيق المحلية"
                : "Failed to initialize local application core"}
            </strong>
            <span>{initError}</span>
          </V2Notice>
        </div>
      ) : (
        <p className="mt-3 text-xs font-normal text-muted-foreground">
          {phase === "holding"
            ? isAr
              ? "جارٍ تجهيز قاعدة البيانات المحلية..."
              : "Finalizing local engine initialization..."
            : copy.v2Flow.initializing}
        </p>
      )}

      {isReady && minElapsed && !initError && (
        <button
          type="button"
          onClick={handleManualSkip}
          className="mt-8 cursor-pointer rounded-full border border-line bg-fill px-4 py-1.5 text-2xs text-muted-foreground transition-colors hover:bg-fill-strong hover:text-foreground"
        >
          {copy.v2Flow.skipSplash}
        </button>
      )}
    </motion.div>
  );
}
