import {
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { desktopApi } from "../shared/api/desktopApi";
import App from "./App";

describe("App", () => {
  beforeEach(() => {
    window.localStorage.clear();
    vi.restoreAllMocks();
  });

  it("offers a new release on every launch until it is installed, and can be skipped", async () => {
    vi.spyOn(desktopApi, "checkGithubReleases").mockResolvedValue([
      {
        tagName: "v9.9.9",
        name: "v9.9.9",
        body: "",
        publishedAt: "2026-12-25T10:00:00Z",
        prerelease: false,
        isNewer: true,
        isCurrent: false,
        installerName: null,
        installerUrl: null,
        installerSizeBytes: null,
      },
    ]);
    const launch = () => render(<App initialExperience="v2-glass" />);
    // The splash has its own skip button, so wait for the reminder first
    const reminder = () =>
      screen.findByText(/فيه تحديث جديد متاح/, {}, { timeout: 5000 });

    const first = launch();
    await reminder();
    const notice = screen.getByRole("status");
    fireEvent.click(within(notice).getByRole("button", { name: "تخطي" }));
    expect(screen.queryByText(/فيه تحديث جديد متاح/)).toBeNull();
    first.unmount();

    launch();
    await reminder();
    fireEvent.click(screen.getByRole("button", { name: "الإعدادات" }));
    expect(
      await screen.findByRole("button", { name: /تحديث جديد متاح: v9\.9\.9/ }),
    ).toBeTruthy();
  }, 15000);
  it("starts in Arabic RTL with binding TweakCN Ressless Dark tokens and switches to English LTR", async () => {
    render(<App />);

    await waitFor(() => {
      expect(document.documentElement.lang).toBe("ar");
      expect(document.documentElement.dir).toBe("rtl");
      expect(
        document.documentElement.style.getPropertyValue("--background"),
      ).toBe("#161616");
      expect(document.documentElement.style.getPropertyValue("--primary")).toBe(
        "#4f6c56",
      );
      expect(document.documentElement.style.getPropertyValue("--card")).toBe(
        "#1e1e1e",
      );
      expect(document.documentElement.style.getPropertyValue("--sidebar")).toBe(
        "#111111",
      );
    });

    const toggle = screen.getByRole("button", { name: "English" });
    fireEvent.click(toggle);

    expect(document.documentElement.lang).toBe("en");
    expect(document.documentElement.dir).toBe("ltr");
  });

  it("switches to Quiet White light mode, supports Ctrl++ zoom, transparency, and reduced motion", async () => {
    render(<App />);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "English" })).toBeTruthy();
    });

    fireEvent.click(screen.getByRole("button", { name: "English" }));

    // Quick Light Mode toggle switches to Quiet White while preserving #4f6c56 primary
    fireEvent.click(screen.getByRole("button", { name: "Quiet Light Mode" }));
    expect(document.documentElement.getAttribute("data-color-mode")).toBe(
      "light",
    );
    expect(document.documentElement.style.getPropertyValue("--primary")).toBe(
      "#4f6c56",
    );

    // Ctrl + + zooms text scale up
    fireEvent.keyDown(window, { key: "+", ctrlKey: true });
    expect(
      document.documentElement.style.getPropertyValue("--font-scale"),
    ).toBe("1.05");

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));

    // Theme switching back to Ressless Dark updates CSS custom properties
    fireEvent.click(screen.getByRole("button", { name: "Ressless Dark" }));
    expect(document.documentElement.getAttribute("data-color-mode")).toBe(
      "dark",
    );
    expect(
      document.documentElement.style.getPropertyValue("--background"),
    ).toBe("#161616");

    // Transparency slider updates --window-opacity
    const opacitySlider = screen.getByLabelText("Window transparency");
    fireEvent.change(opacitySlider, { target: { value: "0.75" } });
    expect(
      document.documentElement.style.getPropertyValue("--window-opacity"),
    ).toBe("0.75");

    const scaleSelect = screen.getByLabelText("Text size");
    fireEvent.change(scaleSelect, { target: { value: "1.15" } });
    expect(
      document.documentElement.style.getPropertyValue("--font-scale"),
    ).toBe("1.15");

    const motionToggle = screen.getByLabelText("Reduce motion");
    fireEvent.click(motionToggle);
    expect(
      document
        .querySelector(".workstation")
        ?.getAttribute("data-reduced-motion"),
    ).toBe("true");
  });
});
