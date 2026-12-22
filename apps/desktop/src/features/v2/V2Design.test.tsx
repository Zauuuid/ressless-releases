import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { enMessages } from "../../i18n/locales/en";
import type { LayersDashboardDto } from "../../shared/api/desktopApi";
import { CostConfirmModal } from "./CostConfirmModal";
import { buildLayersGraph } from "./LayersGraph";
import { ProfileSelectorView } from "./ProfileSelectorView";

afterEach(cleanup);

const side = (accountId: string, s: string, minDepth: number) => ({
  accountId,
  side: s,
  minDepth,
});

const dashboard = (extra: object) =>
  ({
    identities: [
      { accountId: "T", role: "target" },
      { accountId: "I", role: "investigator" },
    ],
    targetSideStates: [side("T", "target", 0)],
    investigatorSideStates: [side("I", "investigator", 0)],
    directedPaths: [],
    proximityPaths: [],
    ...extra,
  }) as unknown as LayersDashboardDto;

describe("buildLayersGraph", () => {
  it("connects the investigator only through a discovered path", () => {
    const unlinked = buildLayersGraph(dashboard({}));
    expect(unlinked.nodes.map((n) => n.id)).toEqual(["T", "I"]);
    expect(unlinked.edges).toEqual([]);

    const linked = buildLayersGraph(
      dashboard({
        targetSideStates: [side("T", "target", 0), side("B", "target", 1)],
        directedPaths: [{ nodes: ["T", "B", "I"] }],
      }),
    );
    expect(linked.edges.map((e) => [e.from.id, e.to.id, e.onPath])).toEqual([
      ["T", "B", true],
      ["B", "I", true],
    ]);
  });

  it("draws no guessed link for deeper accounts and never overlaps nodes", () => {
    const many = Array.from({ length: 30 }, (_, i) =>
      side(`d2-${i}`, "target", 2),
    );
    const graph = buildLayersGraph(
      dashboard({ targetSideStates: [side("T", "target", 0), ...many] }),
    );
    expect(graph.edges).toEqual([]);
    expect(graph.total).toBe(32);
    expect(graph.nodes.length).toBeLessThan(graph.total);
    const spots = new Set(graph.nodes.map((n) => `${n.x},${n.y}`));
    expect(spots.size).toBe(graph.nodes.length);
  });
});

describe("dialogs", () => {
  it("treats Escape as cancel in the paid-spend dialog", () => {
    const onCancel = vi.fn();
    const onConfirm = vi.fn();
    render(
      <CostConfirmModal
        open
        locale="en"
        details={{
          actionTitle: "Fetch",
          targetHandle: "demo",
          provider: "apify",
          estimatedRequests: 1,
          estimatedUsd: 0.05,
          remainingUsd: 4,
        }}
        onCancel={onCancel}
        onConfirm={onConfirm}
      />,
    );
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("deletes a profile from the visible button only after confirming", async () => {
    const onDeleteProfile = vi.fn();
    render(
      <ProfileSelectorView
        copy={enMessages}
        backdropMotion
        profiles={[
          {
            id: "p1",
            name: "Alpha",
            avatarInitial: "A",
            avatarTint: "#1e3a5f",
            avatarUrl: null,
            accounts: [],
            investigationId: null,
            casesCount: 0,
            updatedAt: "2026-01-01T00:00:00Z",
          },
        ]}
        reducedMotion
        onAddUser={vi.fn()}
        onSelectProfile={vi.fn()}
        onEditProfile={vi.fn()}
        onDeleteProfile={onDeleteProfile}
      />,
    );
    const trash = screen.getByRole("button", {
      name: `${enMessages.v2Flow.deleteProfile}: Alpha`,
    });
    trash.focus();
    fireEvent.click(trash);
    fireEvent.keyDown(document, { key: "Escape" });
    await waitFor(() => expect(document.activeElement).toBe(trash));
    expect(onDeleteProfile).not.toHaveBeenCalled();

    fireEvent.click(trash);
    fireEvent.click(screen.getByTestId("v2-delete-profile-confirm"));
    expect(onDeleteProfile).toHaveBeenCalledWith("p1");
  });
});
