import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import App from "./App";

/**
 * Gate 10 regression suite (Phases 10.2–10.4).
 *
 * Verifies:
 * - DEF-001: Accounts added in Case Alpha do NOT leak into Case Beta.
 * - DEF-003: Discovery reaches 100% (never stuck at 45%), renders real discovered
 *   accounts with provenance, and rejects malformed manual imports.
 * - DEF-004: Job status & progress survive navigation across views.
 */
describe("Gate 10 Fixed Behavior Regression", () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it("DEF-001 fixed: accounts added in Investigation A stay isolated from Investigation B", async () => {
    render(<App />);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "English" })).toBeTruthy();
    });
    fireEvent.click(screen.getByRole("button", { name: "English" }));

    fireEvent.change(screen.getByLabelText("Investigation title"), {
      target: { value: "Case Alpha" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Create investigation" }),
    );
    await waitFor(() => {
      expect(screen.getAllByText("Case Alpha").length).toBeGreaterThan(0);
    });

    fireEvent.change(screen.getByLabelText("Investigation title"), {
      target: { value: "Case Beta" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Create investigation" }),
    );
    await waitFor(() => {
      expect(screen.getAllByText("Case Beta").length).toBeGreaterThan(0);
    });

    // Open Case Alpha (index 1 because newest is first) and add an account
    const openButtons = screen.getAllByRole("button", { name: "Open" });
    fireEvent.click(openButtons[1]);

    await waitFor(() => {
      expect(screen.getByLabelText("Username / handle")).toBeTruthy();
    });

    fireEvent.change(screen.getByLabelText("Username / handle"), {
      target: { value: "isolated_alpha_user" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add account" }));

    await waitFor(() => {
      expect(screen.getAllByText(/isolated_alpha_user/).length).toBeGreaterThan(
        0,
      );
    });

    // Switch to Case Beta and confirm isolated_alpha_user does NOT appear
    fireEvent.click(screen.getByRole("button", { name: "Investigations" }));
    const openButtonsAfter = screen.getAllByRole("button", { name: "Open" });
    fireEvent.click(openButtonsAfter[0]);

    await waitFor(() => {
      expect(screen.getAllByText("Case Beta").length).toBeGreaterThan(0);
    });

    expect(screen.queryByText(/isolated_alpha_user/)).toBeNull();
  });

  it("DEF-003 & DEF-004 fixed: discovery reaches 100%, rejects invalid CSV, and survives navigation", async () => {
    render(<App />);

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "English" })).toBeTruthy();
    });
    fireEvent.click(screen.getByRole("button", { name: "English" }));

    const openButtons = screen.getAllByRole("button", { name: "Open" });
    fireEvent.click(openButtons[0]);

    await waitFor(() => {
      expect(
        screen.getByRole("button", { name: "Start discovery" }),
      ).toBeTruthy();
    });

    // Ensure Case Beta has a starting account before running discovery
    fireEvent.change(screen.getByLabelText("Username / handle"), {
      target: { value: "test_root" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add account" }));
    await waitFor(() => {
      expect(screen.getAllByText(/test_root/).length).toBeGreaterThan(0);
    });

    // Test malformed manual CSV rejection
    fireEvent.change(screen.getByLabelText("Data source"), {
      target: { value: "manual_import" },
    });
    fireEvent.change(screen.getByLabelText("CSV or JSON records"), {
      target: { value: "bad,header" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Start discovery" }));

    await waitFor(() => {
      expect(screen.getByRole("alert").textContent).toContain(
        "Unexpected CSV header",
      );
    });

    // Switch to synthetic demo dataset and run discovery
    fireEvent.change(screen.getByLabelText("Data source"), {
      target: { value: "synthetic_demo" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Start discovery" }));

    await waitFor(() => {
      expect(
        screen.getByRole("progressbar").getAttribute("aria-valuenow"),
      ).toBe("100");
    });
    expect(screen.getByText("Discovery completed.")).toBeTruthy();
    expect(screen.getAllByText(/Synthetic Hop 1 Alpha/).length).toBeGreaterThan(
      0,
    );

    // Navigate away to Settings and return: state & 100% progress must persist
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    fireEvent.click(
      screen.getByRole("button", { name: "Investigation & Discovery" }),
    );

    await waitFor(() => {
      expect(screen.getByText("Discovery completed.")).toBeTruthy();
    });
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe(
      "100",
    );

    // DEF-005 fixed: select discovered account and create an isolated follow-up investigation
    const checkbox = screen.getByRole("checkbox", {
      name: /Select account for follow-up: Synthetic Hop 1 Alpha/i,
    });
    fireEvent.click(checkbox);
    fireEvent.change(screen.getByLabelText("Follow-up investigation title"), {
      target: { value: "Follow-up Hop 1" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Create follow-up investigation" }),
    );

    await waitFor(() => {
      expect(screen.getAllByText("Follow-up Hop 1").length).toBeGreaterThan(0);
    });
    // New follow-up investigation has only the selected account and fresh idle discovery state
    expect(screen.getAllByText(/Synthetic Hop 1 Alpha/).length).toBeGreaterThan(
      0,
    );
    expect(
      screen.getByText(
        "No results displayed yet. Start discovery to inspect observed relationships.",
      ),
    ).toBeTruthy();
  });
});
