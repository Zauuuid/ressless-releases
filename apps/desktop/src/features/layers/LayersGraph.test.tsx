import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { enMessages } from "../../i18n/locales/en";
import type { LayersDashboardDto } from "../../shared/api/desktopApi";
import { LayersGraph } from "./LayersGraph";

function makeDashboard(extraNodes = 0): LayersDashboardDto {
  const now = "2026-12-20T12:00:00Z";
  const targetStates = [
    {
      id: "t0",
      investigationId: "inv-1",
      accountId: "target_root",
      side: "target" as const,
      minDepth: 0,
      expansionStatus: "expanded" as const,
      analyticalScore: 100,
      analyticalReasons: [],
      lastErrorCode: null,
      discoveredAt: now,
      expandedAt: now,
      updatedAt: now,
    },
    {
      id: "t1",
      investigationId: "inv-1",
      accountId: "bridge_node",
      side: "target" as const,
      minDepth: 1,
      expansionStatus: "discovered" as const,
      analyticalScore: 60,
      analyticalReasons: ["present_on_opposite_side:+50"],
      lastErrorCode: null,
      discoveredAt: now,
      expandedAt: null,
      updatedAt: now,
    },
  ];

  for (let i = 0; i < extraNodes; i++) {
    targetStates.push({
      id: `extra-${i}`,
      investigationId: "inv-1",
      accountId: `node_${i}`,
      side: "target" as const,
      minDepth: 2,
      expansionStatus: "discovered" as const,
      analyticalScore: 10,
      analyticalReasons: [],
      lastErrorCode: null,
      discoveredAt: now,
      expandedAt: null,
      updatedAt: now,
    });
  }

  return {
    investigationId: "inv-1",
    identities: [
      {
        id: "id-t",
        investigationId: "inv-1",
        role: "target",
        accountId: "target_root",
        createdAt: now,
      },
      {
        id: "id-i",
        investigationId: "inv-1",
        role: "investigator",
        accountId: "inv_root",
        createdAt: now,
      },
    ],
    budget: {
      investigationId: "inv-1",
      maxTargetDepth: 3,
      maxInvestigatorDepth: 3,
      maxAccounts: 500,
      maxExpansions: 50,
      maxRequests: 200,
      desiredPathCount: 3,
      stopOnFirstPath: false,
      mode: "assisted",
      updatedAt: now,
    },
    targetSideStates: targetStates,
    investigatorSideStates: [
      {
        id: "i0",
        investigationId: "inv-1",
        accountId: "inv_root",
        side: "investigator" as const,
        minDepth: 0,
        expansionStatus: "expanded" as const,
        analyticalScore: 100,
        analyticalReasons: [],
        lastErrorCode: null,
        discoveredAt: now,
        expandedAt: now,
        updatedAt: now,
      },
      {
        id: "i1",
        investigationId: "inv-1",
        accountId: "bridge_node",
        side: "investigator" as const,
        minDepth: 1,
        expansionStatus: "queued" as const,
        analyticalScore: 60,
        analyticalReasons: [],
        lastErrorCode: null,
        discoveredAt: now,
        expandedAt: null,
        updatedAt: now,
      },
    ],
    directedPaths: [
      {
        id: "p1",
        investigationId: "inv-1",
        pathKind: "directed",
        pathHash: "h1",
        hopCount: 2,
        nodes: ["target_root", "bridge_node", "inv_root"],
        edges: [
          {
            relationshipId: "r1",
            sourceAccountId: "target_root",
            targetAccountId: "bridge_node",
            relationshipType: "follows",
            traversalDir: "forward",
            freshness: "current",
            observedAt: now,
            source: "export",
          },
        ],
        verificationStatus: "verified_current",
        discoveredAt: now,
      },
    ],
    proximityPaths: [],
    independentGroups: [],
    totalDiscoveredAccounts: 3 + extraNodes,
    totalRelationships: 1,
    maxTargetDepthReached: 2,
    maxInvestigatorDepthReached: 1,
    pendingCount: 2,
    expandedCount: 2,
  };
}

describe("LayersGraph", () => {
  it("caps initial visible nodes progressively and expands on demand", () => {
    const dash = makeDashboard(75);
    const onSelect = vi.fn();
    render(
      <LayersGraph
        copy={enMessages.layers}
        dashboard={dash}
        selectedAccountId=""
        onSelectAccount={onSelect}
      />,
    );

    expect(screen.getByText(/Visible nodes:\s*50 \/ 78/)).toBeTruthy();
    fireEvent.click(screen.getByText(enMessages.layers.graphShowMoreButton));
    expect(screen.getByText(/Visible nodes:\s*78 \/ 78/)).toBeTruthy();
  });

  it("filters nodes, selects a node, and saves inline annotation", async () => {
    const dash = makeDashboard(0);
    const onSelect = vi.fn();
    render(
      <LayersGraph
        copy={enMessages.layers}
        dashboard={dash}
        selectedAccountId="bridge_node"
        onSelectAccount={onSelect}
      />,
    );

    const svg = screen.getByRole("img", {
      name: enMessages.layers.viewGraphTab,
    });
    expect(svg.querySelectorAll("line").length).toBe(1);

    const spy = vi.spyOn(
      (await import("../../shared/api/desktopApi")).desktopApi,
      "layersUpsertAnnotation",
    );
    fireEvent.change(screen.getByLabelText(enMessages.layers.noteLabel), {
      target: { value: "Key connector" },
    });
    fireEvent.click(screen.getByText(enMessages.layers.saveAnnotationButton));

    await waitFor(() => {
      expect(spy).toHaveBeenCalledWith(
        expect.objectContaining({
          investigationId: "inv-1",
          accountId: "bridge_node",
          note: "Key connector",
        }),
      );
    });
  });
});
