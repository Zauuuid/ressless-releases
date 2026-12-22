import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { arMessages } from "../../i18n/locales/ar";
import { HybridSplash } from "./HybridSplash";

describe("HybridSplash 3-second gated state machine", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("never exits before 3 seconds and holds at 90% until isReady=true", () => {
    const onComplete = vi.fn();
    const { rerender } = render(
      <HybridSplash
        copy={arMessages}
        reducedMotion={false}
        isReady={false}
        minDurationMs={3000}
        onComplete={onComplete}
      />,
    );

    // At 2.5s: still in intro, not completed
    act(() => {
      vi.advanceTimersByTime(2500);
    });
    expect(onComplete).not.toHaveBeenCalled();

    // Past 3.0s while isReady=false: holds at pre-outro ("holding"), does NOT complete
    act(() => {
      vi.advanceTimersByTime(2000);
    });
    expect(onComplete).not.toHaveBeenCalled();
    expect(screen.getByTestId("v2-hybrid-splash")).toBeTruthy();

    // Flip isReady=true -> enters outro (~380ms) -> calls onComplete
    rerender(
      <HybridSplash
        copy={arMessages}
        reducedMotion={false}
        isReady={true}
        minDurationMs={3000}
        onComplete={onComplete}
      />,
    );

    act(() => {
      vi.advanceTimersByTime(500);
    });
    expect(onComplete).toHaveBeenCalledTimes(1);
  });

  it("shows Retry button when initError is present", () => {
    const onRetry = vi.fn();
    render(
      <HybridSplash
        copy={arMessages}
        reducedMotion={false}
        isReady={false}
        initError="Database error"
        onRetryInit={onRetry}
        minDurationMs={3000}
        onComplete={vi.fn()}
      />,
    );

    act(() => {
      vi.advanceTimersByTime(3100);
    });

    const retryBtn = screen.getByRole("button");
    fireEvent.click(retryBtn);
    expect(onRetry).toHaveBeenCalledTimes(1);
  });
});
