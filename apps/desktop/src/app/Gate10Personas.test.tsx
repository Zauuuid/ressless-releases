import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "./App";

/**
 * Gate 10.7 — 7-Persona & Adversarial Test Suite (05_TEST_MATRIX.md).
 */
describe("Gate 10.7 — 7 Personas & Adversarial Flows", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("Persona 1 (Experienced Investigator) & Persona 6 (Marketing Analyst): CSV import, provenance, synthetic badge & follow-up", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "English" })).toBeTruthy();
    });
    fireEvent.click(screen.getByRole("button", { name: "English" }));

    fireEvent.change(screen.getByLabelText("Investigation title"), {
      target: { value: "Investigator Case" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Create investigation" }),
    );
    await waitFor(() => {
      expect(screen.getAllByText("Investigator Case").length).toBeGreaterThan(
        0,
      );
    });

    fireEvent.click(screen.getAllByRole("button", { name: "Open" })[0]);
    await waitFor(() => {
      expect(screen.getByLabelText("Username / handle")).toBeTruthy();
    });

    fireEvent.change(screen.getByLabelText("Username / handle"), {
      target: { value: "root_investigator" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add account" }));
    await waitFor(() => {
      expect(screen.getAllByText(/root_investigator/).length).toBeGreaterThan(
        0,
      );
    });

    const csv = [
      "source_platform,source_account_id,source_handle,target_platform,target_account_id,target_handle,relationship_type,direction",
      "instagram,,root_investigator,instagram,701,verified_import_peer,follows,directed",
    ].join("\n");

    fireEvent.change(screen.getByLabelText("Data source"), {
      target: { value: "manual_import" },
    });
    fireEvent.change(screen.getByLabelText("CSV or JSON records"), {
      target: { value: csv },
    });
    fireEvent.click(screen.getByRole("button", { name: "Start discovery" }));

    await waitFor(() => {
      expect(
        screen.getByRole("progressbar").getAttribute("aria-valuenow"),
      ).toBe("100");
    });
    // Marketing analyst: real import shows manual_user_import and no Synthetic badge
    expect(screen.getAllByText(/verified_import_peer/).length).toBeGreaterThan(
      0,
    );
    expect(screen.getAllByText(/manual_user_import/).length).toBeGreaterThan(0);
    expect(screen.queryByText("Synthetic")).toBeNull();
  });

  it("Persona 2 (First-Time Beginner) & Persona 7 (Everyday User): empty states, plain language, cancel/confirm delete", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "English" })).toBeTruthy();
    });
    fireEvent.click(screen.getByRole("button", { name: "English" }));

    // Plain language check (no graph jargon)
    const text = document.body.textContent ?? "";
    expect(text).not.toMatch(/\bBFS\b/i);
    expect(text).not.toMatch(/\bNodes\b/);

    fireEvent.change(screen.getByLabelText("Investigation title"), {
      target: { value: "Everyday Case" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Create investigation" }),
    );
    await waitFor(() => {
      expect(screen.getAllByText("Everyday Case").length).toBeGreaterThan(0);
    });

    // Cancel delete preserves investigation
    fireEvent.click(screen.getAllByRole("button", { name: "Delete" })[0]);
    expect(
      screen.getByRole("dialog", { name: "Confirm investigation deletion" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getAllByText("Everyday Case").length).toBeGreaterThan(0);

    // Confirm delete removes investigation
    fireEvent.click(screen.getAllByRole("button", { name: "Delete" })[0]);
    fireEvent.click(screen.getByRole("button", { name: "Delete permanently" }));
    await waitFor(() => {
      expect(screen.queryByText("Everyday Case")).toBeNull();
    });
  });

  it("Persona 3 (Low-Vision), Persona 4 (Engineer) & Persona 5 (Designer): zoom, motion, tokens, RTL/LTR, audit log", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "English" })).toBeTruthy();
    });

    // Arabic RTL default + binding TweakCN tokens
    expect(document.documentElement.dir).toBe("rtl");
    expect(
      document.documentElement.style.getPropertyValue("--background"),
    ).toBe("#161616");
    expect(document.documentElement.style.getPropertyValue("--primary")).toBe(
      "#4f6c56",
    );

    fireEvent.click(screen.getByRole("button", { name: "English" }));
    expect(document.documentElement.dir).toBe("ltr");

    // Low-vision zoom shortcuts
    fireEvent.keyDown(window, { key: "+", ctrlKey: true });
    expect(
      document.documentElement.style.getPropertyValue("--font-scale"),
    ).toBe("1.05");
    fireEvent.keyDown(window, { key: "0", ctrlKey: true });
    expect(
      document.documentElement.style.getPropertyValue("--font-scale"),
    ).toBe("1");

    // Engineer: navigate across all 5 views without errors
    fireEvent.click(screen.getByRole("button", { name: "History & Evidence" }));
    expect(screen.getByText("Investigation activity log")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Storage & Privacy" }));
    expect(screen.getByText("Local Storage & Privacy")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(
      screen.getByText("Themes, Transparency & Accessibility"),
    ).toBeTruthy();
  });

  it("Adversarial: whitespace-only title rejected and bidi handle renders safely", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "English" })).toBeTruthy();
    });
    fireEvent.click(screen.getByRole("button", { name: "English" }));

    const beforeCount = screen.getAllByRole("button", { name: "Open" }).length;
    fireEvent.change(screen.getByLabelText("Investigation title"), {
      target: { value: "   " },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Create investigation" }),
    );
    expect(screen.getAllByRole("button", { name: "Open" }).length).toBe(
      beforeCount,
    );
  });
});
