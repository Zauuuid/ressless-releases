import { useMemo, useState } from "react";
import type { LayersMessages } from "../../i18n/types";
import {
  desktopApi,
  type InvestigationSideDto,
  type LayersDashboardDto,
} from "../../shared/api/desktopApi";
import { Button } from "../../shared/ui/Button";
import { Input, Select } from "../../shared/ui/Input";
import { Surface } from "../../shared/ui/Surface";

interface LayersGraphProps {
  copy: LayersMessages;
  dashboard: LayersDashboardDto;
  selectedAccountId: string;
  onSelectAccount: (accountId: string) => void;
  onAnnotationSaved?: () => void;
}

interface PositionedNode {
  accountId: string;
  x: number;
  y: number;
  role:
    "target_root" | "investigator_root" | "shared" | "target" | "investigator";
  minDepth: number;
}

export function LayersGraph({
  copy,
  dashboard,
  selectedAccountId,
  onSelectAccount,
  onAnnotationSaved,
}: LayersGraphProps) {
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [sideFilter, setSideFilter] = useState<"all" | InvestigationSideDto>(
    "all",
  );
  const [connectingOnly, setConnectingOnly] = useState<boolean>(false);
  const [maxVisibleNodes, setMaxVisibleNodes] = useState<number>(50);

  // Inline annotation editor state
  const [note, setNote] = useState<string>("");
  const [tagsText, setTagsText] = useState<string>("");
  const [userPriority, setUserPriority] = useState<number>(0);
  const [isExcluded, setIsExcluded] = useState<boolean>(false);
  const [savedNotice, setSavedNotice] = useState<string>("");

  const connectingNodeSet = useMemo(() => {
    const set = new Set<string>();
    for (const p of [...dashboard.directedPaths, ...dashboard.proximityPaths]) {
      for (const n of p.nodes) {
        set.add(n);
      }
    }
    return set;
  }, [dashboard.directedPaths, dashboard.proximityPaths]);

  const { visibleNodes, totalMatchedNodes, edges } = useMemo(() => {
    const targetIds = new Set(
      dashboard.targetSideStates.map((s) => s.accountId),
    );
    const invIds = new Set(
      dashboard.investigatorSideStates.map((s) => s.accountId),
    );
    const targetRoot = dashboard.identities.find(
      (i) => i.role === "target",
    )?.accountId;
    const invRoot = dashboard.identities.find(
      (i) => i.role === "investigator",
    )?.accountId;

    const allAccountIds = Array.from(new Set([...targetIds, ...invIds])).filter(
      (id) => {
        if (
          searchQuery.trim() &&
          !id.toLowerCase().includes(searchQuery.trim().toLowerCase())
        ) {
          return false;
        }
        if (sideFilter === "target" && !targetIds.has(id)) return false;
        if (sideFilter === "investigator" && !invIds.has(id)) return false;
        if (connectingOnly && !connectingNodeSet.has(id)) return false;
        return true;
      },
    );

    const sliced = allAccountIds.slice(0, maxVisibleNodes);
    const visibleSet = new Set(sliced);

    const positioned: PositionedNode[] = sliced.map((id, idx) => {
      const tState = dashboard.targetSideStates.find((s) => s.accountId === id);
      const iState = dashboard.investigatorSideStates.find(
        (s) => s.accountId === id,
      );
      const isShared = targetIds.has(id) && invIds.has(id);
      const role: PositionedNode["role"] =
        id === targetRoot
          ? "target_root"
          : id === invRoot
            ? "investigator_root"
            : isShared
              ? "shared"
              : targetIds.has(id)
                ? "target"
                : "investigator";

      const depth = tState?.minDepth ?? iState?.minDepth ?? 1;

      let x = 340;
      if (role === "target_root") x = 70;
      else if (role === "investigator_root") x = 610;
      else if (role === "shared") x = 340;
      else if (role === "target") x = Math.min(280, 120 + depth * 60);
      else x = Math.max(400, 560 - depth * 60);

      const y = 50 + (idx % 7) * 46;
      return { accountId: id, x, y, role, minDepth: depth };
    });

    const posMap = new Map(positioned.map((n) => [n.accountId, n]));
    const graphEdges: {
      key: string;
      from: PositionedNode;
      to: PositionedNode;
      kind: "directed" | "proximity";
      highlighted: boolean;
    }[] = [];

    for (const p of dashboard.directedPaths) {
      for (const e of p.edges) {
        const from = posMap.get(e.sourceAccountId);
        const to = posMap.get(e.targetAccountId);
        if (
          from &&
          to &&
          visibleSet.has(from.accountId) &&
          visibleSet.has(to.accountId)
        ) {
          graphEdges.push({
            key: `d-${p.id}-${e.relationshipId}`,
            from,
            to,
            kind: "directed",
            highlighted:
              selectedAccountId !== "" && p.nodes.includes(selectedAccountId),
          });
        }
      }
    }

    for (const p of dashboard.proximityPaths) {
      for (const e of p.edges) {
        const from = posMap.get(e.sourceAccountId);
        const to = posMap.get(e.targetAccountId);
        if (
          from &&
          to &&
          visibleSet.has(from.accountId) &&
          visibleSet.has(to.accountId)
        ) {
          graphEdges.push({
            key: `p-${p.id}-${e.relationshipId}`,
            from,
            to,
            kind: "proximity",
            highlighted:
              selectedAccountId !== "" && p.nodes.includes(selectedAccountId),
          });
        }
      }
    }

    return {
      visibleNodes: positioned,
      totalMatchedNodes: allAccountIds.length,
      edges: graphEdges,
    };
  }, [
    dashboard,
    searchQuery,
    sideFilter,
    connectingOnly,
    connectingNodeSet,
    maxVisibleNodes,
    selectedAccountId,
  ]);

  const handleSaveInlineAnnotation = async () => {
    if (!selectedAccountId) return;
    await desktopApi.layersUpsertAnnotation({
      investigationId: dashboard.investigationId,
      accountId: selectedAccountId,
      note: note.trim() ? note.trim() : null,
      tags: tagsText
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean),
      userPriority,
      isExcluded,
    });
    setSavedNotice(copy.annotationSavedStatus);
    onAnnotationSaved?.();
  };

  return (
    <div className="flex flex-col gap-[var(--space-4)]">
      <Surface className="p-[var(--space-4)]">
        <div className="flex flex-wrap items-center justify-between gap-[var(--space-3)]">
          <div className="flex flex-wrap items-center gap-[var(--space-2)]">
            <Input
              aria-label={copy.graphSearchPlaceholder}
              placeholder={copy.graphSearchPlaceholder}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="w-56"
            />
            <Select
              aria-label={copy.sideLabel}
              value={sideFilter}
              onChange={(e) =>
                setSideFilter(
                  e.target.value as "all" | "target" | "investigator",
                )
              }
            >
              <option value="all">{copy.sideAll}</option>
              <option value="target">{copy.sideTarget}</option>
              <option value="investigator">{copy.sideInvestigator}</option>
            </Select>
            <label className="flex items-center gap-1.5 text-xs text-[var(--foreground)]">
              <input
                type="checkbox"
                checked={connectingOnly}
                onChange={(e) => setConnectingOnly(e.target.checked)}
              />
              {copy.graphConnectingOnlyLabel}
            </label>
          </div>

          <div className="flex items-center gap-[var(--space-2)] text-xs text-[var(--muted-foreground)]">
            <span>
              {copy.graphVisibleCountLabel} {visibleNodes.length} /{" "}
              {totalMatchedNodes}
            </span>
            {visibleNodes.length < totalMatchedNodes && (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => setMaxVisibleNodes((n) => n + 50)}
              >
                {copy.graphShowMoreButton}
              </Button>
            )}
          </div>
        </div>

        {/* Legend */}
        <div className="mt-[var(--space-3)] flex flex-wrap gap-4 text-[11px] text-[var(--muted-foreground)]">
          <span className="inline-flex items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-full bg-[var(--chart-1)]" />
            {copy.graphLegendTarget}
          </span>
          <span className="inline-flex items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-full bg-[var(--chart-2)]" />
            {copy.graphLegendInvestigator}
          </span>
          <span className="inline-flex items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-full bg-[var(--primary)]" />
            {copy.graphLegendShared}
          </span>
          <span>—— {copy.graphLegendDirected}</span>
          <span>- - - {copy.graphLegendProximity}</span>
        </div>

        {/* Progressive SVG Canvas */}
        <div className="mt-[var(--space-3)] overflow-x-auto rounded-[var(--radius-md)] border border-[var(--border)] bg-[var(--background)] p-2">
          <svg
            viewBox="0 0 680 380"
            className="h-[340px] w-full min-w-[600px]"
            role="img"
            aria-label={copy.viewGraphTab}
          >
            <defs>
              <marker
                id="layers-arrow"
                viewBox="0 0 10 10"
                refX="8"
                refY="5"
                markerWidth="6"
                markerHeight="6"
                orient="auto-start-reverse"
              >
                <path d="M 0 1 L 10 5 L 0 9 z" fill="var(--primary)" />
              </marker>
            </defs>

            {edges.map((edge) => (
              <line
                key={edge.key}
                x1={edge.from.x}
                y1={edge.from.y}
                x2={edge.to.x}
                y2={edge.to.y}
                stroke={
                  edge.highlighted
                    ? "var(--primary)"
                    : edge.kind === "directed"
                      ? "var(--chart-1)"
                      : "var(--chart-4)"
                }
                strokeWidth={edge.highlighted ? 2.5 : 1.5}
                strokeDasharray={edge.kind === "proximity" ? "5 4" : undefined}
                markerEnd={
                  edge.kind === "directed" ? "url(#layers-arrow)" : undefined
                }
                opacity={0.85}
              />
            ))}

            {visibleNodes.map((node) => {
              const isSelected = node.accountId === selectedAccountId;
              const fill =
                node.role === "shared"
                  ? "var(--primary)"
                  : node.role === "target_root" || node.role === "target"
                    ? "var(--chart-1)"
                    : "var(--chart-2)";

              return (
                <g
                  key={node.accountId}
                  transform={`translate(${node.x}, ${node.y})`}
                  onClick={() => onSelectAccount(node.accountId)}
                  className="cursor-pointer"
                >
                  <circle
                    r={isSelected ? 18 : 14}
                    fill={fill}
                    stroke={isSelected ? "var(--foreground)" : "var(--border)"}
                    strokeWidth={isSelected ? 2.5 : 1.5}
                  />
                  <text
                    y={26}
                    textAnchor="middle"
                    fill="var(--foreground)"
                    fontSize="10"
                  >
                    {node.accountId}
                  </text>
                </g>
              );
            })}
          </svg>
        </div>
      </Surface>

      {/* Inline Annotation Editor when a node is selected */}
      {selectedAccountId && (
        <Surface className="p-[var(--space-4)]">
          <div className="flex items-center justify-between gap-2">
            <h4 className="text-sm font-semibold text-[var(--foreground)]">
              {selectedAccountId}
            </h4>
            {savedNotice && (
              <span className="text-xs text-[var(--primary)]">
                {savedNotice}
              </span>
            )}
          </div>
          <div className="mt-[var(--space-3)] grid gap-[var(--space-3)] sm:grid-cols-4">
            <Input
              aria-label={copy.noteLabel}
              placeholder={copy.noteLabel}
              value={note}
              onChange={(e) => setNote(e.target.value)}
            />
            <Input
              aria-label={copy.tagsLabel}
              placeholder={copy.tagsLabel}
              value={tagsText}
              onChange={(e) => setTagsText(e.target.value)}
            />
            <Select
              aria-label={copy.userPriorityLabel}
              value={String(userPriority)}
              onChange={(e) => setUserPriority(Number(e.target.value))}
            >
              <option value="-1">-1</option>
              <option value="0">0</option>
              <option value="1">+1</option>
            </Select>
            <div className="flex items-center gap-3">
              <label className="flex items-center gap-1.5 text-xs text-[var(--foreground)]">
                <input
                  type="checkbox"
                  checked={isExcluded}
                  onChange={(e) => setIsExcluded(e.target.checked)}
                />
                {copy.excludedLabel}
              </label>
              <Button
                size="sm"
                onClick={() => void handleSaveInlineAnnotation()}
              >
                {copy.saveAnnotationButton}
              </Button>
            </div>
          </div>
        </Surface>
      )}
    </div>
  );
}
