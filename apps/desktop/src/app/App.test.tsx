import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "./App";

describe("App", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });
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
