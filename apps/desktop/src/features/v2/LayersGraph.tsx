import type { LocaleMessages } from "../../i18n/types";
import type { LayersDashboardDto } from "../../shared/api/desktopApi";
import { cn } from "../../shared/ui/cn";

const WIDTH = 960;
const PAD_X = 110;
const ROW_GAP = 84;
const MAX_PER_COLUMN = 6;
const MAX_LABEL = 20;

export interface GraphNode {
  id: string;
  side: "target" | "investigator";
  depth: number;
  x: number;
  y: number;
}

export interface GraphEdge {
  from: GraphNode;
  to: GraphNode;
  onPath: boolean;
}

/**
 * Lays accounts out in columns from the target to the investigator.
 * Lines are only drawn for links the data states: an account one step away
 * from a root, or two neighbours inside a discovered path.
 */
export function buildLayersGraph(dashboard: LayersDashboardDto) {
  const paths = [...dashboard.directedPaths, ...dashboard.proximityPaths];
  const onPathIds = new Set(paths.flatMap((p) => p.nodes));
  const rootOf = (side: "target" | "investigator") =>
    dashboard.identities.find((i) => i.role === side)?.accountId ??
    (side === "target"
      ? dashboard.targetSideStates
      : dashboard.investigatorSideStates
    ).find((s) => s.minDepth === 0)?.accountId;
  const targetId = rootOf("target");
  const investigatorId = rootOf("investigator");

  const placed = new Map<string, Omit<GraphNode, "x" | "y">>();
  if (targetId)
    placed.set(targetId, { id: targetId, side: "target", depth: 0 });
  if (investigatorId && !placed.has(investigatorId))
    placed.set(investigatorId, {
      id: investigatorId,
      side: "investigator",
      depth: 0,
    });
  for (const s of [
    ...dashboard.targetSideStates,
    ...dashboard.investigatorSideStates,
  ]) {
    if (!placed.has(s.accountId))
      placed.set(s.accountId, {
        id: s.accountId,
        side: s.side === "investigator" ? "investigator" : "target",
        depth: s.minDepth,
      });
  }

  const all = [...placed.values()];
  const depths = (side: GraphNode["side"]) =>
    [...new Set(all.filter((n) => n.side === side).map((n) => n.depth))].sort(
      (a, b) => a - b,
    );
  const columns = [
    ...depths("target").map((depth) => ({ side: "target", depth })),
    ...depths("investigator")
      .reverse()
      .map((depth) => ({ side: "investigator", depth })),
  ].map((col) =>
    all
      .filter((n) => n.side === col.side && n.depth === col.depth)
      .sort((a, b) => Number(onPathIds.has(b.id)) - Number(onPathIds.has(a.id)))
      .slice(0, MAX_PER_COLUMN),
  );

  const height =
    Math.max(4, ...columns.map((c) => c.length)) * ROW_GAP + ROW_GAP / 2;
  const nodes: GraphNode[] = columns.flatMap((col, ci) =>
    col.map((n, ri) => ({
      ...n,
      x:
        columns.length === 1
          ? WIDTH / 2
          : PAD_X + (ci * (WIDTH - 2 * PAD_X)) / (columns.length - 1),
      y: height / 2 + (ri - (col.length - 1) / 2) * ROW_GAP - 10,
    })),
  );

  const byId = new Map(nodes.map((n) => [n.id, n]));
  const edges = new Map<string, GraphEdge>();
  const link = (a: string | undefined, b: string, onPath: boolean) => {
    const from = a ? byId.get(a) : undefined;
    const to = byId.get(b);
    if (!from || !to || from === to) return;
    const key = [from.id, to.id].sort().join("|");
    edges.set(key, { from, to, onPath: onPath || !!edges.get(key)?.onPath });
  };
  for (const s of dashboard.targetSideStates)
    if (s.minDepth === 1) link(targetId, s.accountId, false);
  for (const s of dashboard.investigatorSideStates)
    if (s.minDepth === 1) link(investigatorId, s.accountId, false);
  for (const p of paths)
    p.nodes.slice(1).forEach((id, i) => link(p.nodes[i], id, true));

  return {
    nodes,
    edges: [...edges.values()].sort(
      (a, b) => Number(a.onPath) - Number(b.onPath),
    ),
    height,
    onPathIds,
    total: all.length,
  };
}

interface LayersGraphProps {
  copy: LocaleMessages;
  dashboard: LayersDashboardDto;
  labelFor: (accountId: string) => string;
}

export function LayersGraph({ copy, dashboard, labelFor }: LayersGraphProps) {
  const { nodes, edges, height, onPathIds, total } =
    buildLayersGraph(dashboard);
  // Target sits where reading starts: right in Arabic, left in English.
  const px = (x: number) => (copy.dir === "rtl" ? WIDTH - x : x);
  const legend = [
    { label: copy.layers.graphLegendTarget, className: "bg-primary" },
    { label: copy.layers.graphLegendInvestigator, className: "bg-ring" },
    {
      label: copy.layers.graphLegendShared,
      className: "bg-inset ring-2 ring-ice",
    },
  ];

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      <div className="v2-inset flex min-h-0 flex-1 overflow-auto">
        <svg
          viewBox={`0 0 ${WIDTH} ${height}`}
          className="m-auto max-h-full min-h-80 w-full min-w-[720px]"
          role="img"
          aria-label={`${copy.layers.viewGraphTab}: ${nodes
            .map((n) => labelFor(n.id))
            .join(", ")}`}
        >
          {edges.map(({ from, to, onPath }) => (
            <line
              key={`${from.id}|${to.id}`}
              x1={px(from.x)}
              y1={from.y}
              x2={px(to.x)}
              y2={to.y}
              className={onPath ? "stroke-ice" : "stroke-line-strong"}
              strokeWidth={onPath ? 2.5 : 1.5}
            />
          ))}
          {nodes.map((n) => {
            const root = n.depth === 0;
            const label = labelFor(n.id);
            return (
              <g key={n.id} data-testid="layers-graph-node">
                <title>{label}</title>
                <circle
                  cx={px(n.x)}
                  cy={n.y}
                  r={root ? 26 : 15}
                  strokeWidth={root ? 0 : 2}
                  className={cn(
                    root
                      ? n.side === "target"
                        ? "fill-primary"
                        : "fill-ring"
                      : "fill-[var(--surface-panel)]",
                    !root &&
                      (onPathIds.has(n.id) ? "stroke-ice" : "stroke-ring/60"),
                  )}
                />
                <text
                  x={px(n.x)}
                  y={n.y + (root ? 48 : 36)}
                  textAnchor="middle"
                  direction="ltr"
                  fontSize={root ? 15 : 14}
                  className={cn(
                    "font-mono-code",
                    root || onPathIds.has(n.id)
                      ? "fill-foreground"
                      : "fill-muted-foreground",
                  )}
                >
                  {label.length > MAX_LABEL
                    ? `${label.slice(0, MAX_LABEL - 1)}…`
                    : label}
                </text>
              </g>
            );
          })}
        </svg>
      </div>

      <div className="flex flex-wrap items-center gap-x-5 gap-y-1 text-2xs text-muted-foreground">
        {legend.map((item) => (
          <span key={item.label} className="flex items-center gap-2">
            <span
              className={cn("h-2.5 w-2.5 rounded-full", item.className)}
              aria-hidden="true"
            />
            {item.label}
          </span>
        ))}
        <span>{copy.layers.graphHint}</span>
        <span className="ms-auto">
          {copy.layers.graphVisibleCountLabel}{" "}
          <bdi dir="ltr">
            {nodes.length} / {total}
          </bdi>
        </span>
      </div>
    </div>
  );
}
