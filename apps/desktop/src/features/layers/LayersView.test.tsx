import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { enMessages } from "../../i18n/locales/en";
import { LayersView } from "./LayersView";

describe("LayersView", () => {
  it("renders empty prompt when no investigation is selected", () => {
    render(
      <LayersView
        copy={enMessages.layers}
        selectedInvestigation={null}
        accounts={[]}
      />,
    );
    expect(
      screen.getByText(enMessages.layers.noInvestigationSelected),
    ).toBeTruthy();
  });

  it("loads dashboard KPIs, filters explorer, and opens account dossier", async () => {
    render(
      <LayersView
        copy={enMessages.layers}
        selectedInvestigation={{
          id: "inv-demo-1",
          title: "Demo Investigation",
          description: null,
          status: "active",
          retentionDays: null,
          createdAt: "2026-12-20T10:00:00Z",
          updatedAt: "2026-12-20T10:00:00Z",
        }}
        accounts={[
          {
            id: "target_demo",
            platform: "instagram",
            platformAccountId: null,
            canonicalKey: "instagram:handle:target_demo",
            primaryHandle: "target_demo",
            displayName: "Target Demo",
            createdAt: "2026-12-20T10:00:00Z",
            updatedAt: "2026-12-20T10:00:00Z",
          },
        ]}
      />,
    );

    await waitFor(() => {
      expect(screen.getAllByText("bridge_demo").length).toBeGreaterThan(0);
    });

    expect(
      screen.getByText("target_demo → bridge_demo → investigator_demo"),
    ).toBeTruthy();

    // Open dossier for bridge_demo
    fireEvent.click(screen.getAllByText("bridge_demo")[0]);

    await waitFor(() => {
      expect(
        screen.getByText(enMessages.layers.saveAnnotationButton),
      ).toBeTruthy();
    });

    const spy = vi.spyOn(
      (await import("../../shared/api/desktopApi")).desktopApi,
      "layersUpsertAnnotation",
    );
    fireEvent.click(screen.getByText(enMessages.layers.saveAnnotationButton));
    await waitFor(() => {
      expect(spy).toHaveBeenCalledTimes(1);
    });
  });
});
