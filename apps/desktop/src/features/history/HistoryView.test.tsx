import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { messages } from "../../i18n/messages";
import { HistoryView } from "./HistoryView";

describe("HistoryView", () => {
  it("renders timeline with visible source, localized timestamp, and sensitive-data warning in English", () => {
    render(<HistoryView copy={messages.en.history} locale="en" />);

    expect(
      screen.getByText(messages.en.history.exportWarningTitle),
    ).toBeTruthy();
    expect(screen.getAllByText(/synthetic_mock/).length).toBeGreaterThan(0);
    expect(screen.getAllByText(/Dec 20, 2026/).length).toBeGreaterThan(0);
  });

  it("displays technical SHA-256 hash and custody notes when expanded, and switches to Arabic", () => {
    const { rerender } = render(
      <HistoryView copy={messages.en.history} locale="en" />,
    );

    const secondItem = screen.getByRole("button", {
      name: /Snapshot \(1\.0\.0\)/i,
    });
    fireEvent.click(secondItem);
    expect(secondItem.getAttribute("aria-pressed")).toBe("true");

    const firstItem = screen.getByRole("button", {
      name: /Profile bio observation/i,
    });
    fireEvent.click(firstItem);

    fireEvent.click(
      screen.getByText(messages.en.history.technicalDetailsToggle),
    );
    expect(
      screen.getByText(
        "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
      ),
    ).toBeTruthy();
    expect(
      screen.getByText("Synthetic preview record for UI verification only."),
    ).toBeTruthy();

    rerender(<HistoryView copy={messages.ar.history} locale="ar" />);
    expect(
      screen.getByText(messages.ar.history.exportWarningTitle),
    ).toBeTruthy();
    expect(screen.getByText(messages.ar.history.sectionTitle)).toBeTruthy();
  });

  it("separates current vs historical investigations, displays audit events, and resets stale selection", async () => {
    const invA = {
      id: "inv-a",
      title: "Case Alpha",
      description: null,
      status: "active",
      retentionDays: 30,
      createdAt: "2026-12-20T10:00:00Z",
      updatedAt: "2026-12-20T10:00:00Z",
    };
    const invB = {
      id: "inv-b",
      title: "Case Beta",
      description: null,
      status: "active",
      retentionDays: 30,
      createdAt: "2026-12-20T09:00:00Z",
      updatedAt: "2026-12-20T09:00:00Z",
    };

    const { rerender } = render(
      <HistoryView
        copy={messages.en.history}
        locale="en"
        currentInvestigation={invA}
        investigations={[invA, invB]}
        entries={[
          {
            id: "entry-a1",
            timestamp: "2026-12-20T10:00:00Z",
            entryType: "snapshot",
            title: "Alpha Snapshot",
            source: "manual_user_import",
            stateKind: "changed",
          },
        ]}
        auditEvents={[
          {
            id: "aud-a1",
            actor: "local_user",
            action: "alpha_action",
            targetType: "investigation",
            targetId: "inv-a",
            detailsJson: "{}",
            createdAt: "2026-12-20T10:00:00Z",
          },
        ]}
        onLoadHistoricalRecords={async () => ({
          timeline: [
            {
              id: "entry-b1",
              timestamp: "2026-12-20T09:00:00Z",
              entryType: "snapshot",
              title: "Beta Historical Snapshot",
              source: "manual_user_import",
              stateKind: "changed",
            },
          ],
          auditEvents: [
            {
              id: "aud-b1",
              actor: "local_user",
              action: "beta_historical_action",
              targetType: "investigation",
              targetId: "inv-b",
              detailsJson: "{}",
              createdAt: "2026-12-20T09:00:00Z",
            },
          ],
        })}
      />,
    );

    expect(screen.getAllByText("Alpha Snapshot").length).toBeGreaterThan(0);
    expect(screen.getByText(/alpha_action/)).toBeTruthy();

    // Switch to historical investigation tab
    fireEvent.click(
      screen.getByRole("button", {
        name: messages.en.history.historicalInvestigationsTab,
      }),
    );

    expect(await screen.findAllByText("Beta Historical Snapshot")).toBeTruthy();
    expect(screen.getByText(/beta_historical_action/)).toBeTruthy();
    expect(screen.queryByText(/alpha_action/)).toBeNull();

    // Switching back to current with new entries resets selection cleanly
    fireEvent.click(
      screen.getByRole("button", {
        name: new RegExp(messages.en.history.currentInvestigationTab),
      }),
    );
    rerender(
      <HistoryView
        copy={messages.en.history}
        locale="en"
        currentInvestigation={invA}
        investigations={[invA, invB]}
        entries={[
          {
            id: "entry-a2",
            timestamp: "2026-12-20T11:00:00Z",
            entryType: "snapshot",
            title: "Alpha Second Snapshot",
            source: "manual_user_import",
            stateKind: "changed",
          },
        ]}
        auditEvents={[]}
      />,
    );
    expect(screen.getAllByText("Alpha Second Snapshot").length).toBeGreaterThan(
      0,
    );
  });
});
