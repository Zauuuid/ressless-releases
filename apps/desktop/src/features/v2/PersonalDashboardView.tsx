import { useMemo, useState } from "react";
import { Eye, Layers, Search, Trash2, Users, X } from "lucide-react";
import type { LocaleMessages } from "../../i18n/types";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { Input } from "../../shared/ui/Input";
import { cn } from "../../shared/ui/cn";
import { V2ProfileAvatar } from "./V2ProfileAvatar";
import { V2ContextMenu } from "./V2ContextMenu";
import { V2Badge, V2Empty, V2Header, V2Segmented, V2Stat } from "./V2Ui";
import { filterRelationships } from "./v2Data";
import type {
  V2PersonalSnapshot,
  V2Profile,
  V2RelationshipFilter,
} from "./v2Types";

interface PersonalDashboardViewProps {
  copy: LocaleMessages;
  profile: V2Profile;
  snapshot: V2PersonalSnapshot;
  onBack?: () => void;
  onSwitchProfile: () => void;
  onOpenLayers: () => void;
}

export function PersonalDashboardView({
  copy,
  profile,
  snapshot,
  onBack,
  onSwitchProfile,
  onOpenLayers,
}: PersonalDashboardViewProps) {
  const isAr = copy.dir === "rtl";
  const [filter, setFilter] = useState<V2RelationshipFilter>("mutual");
  const [query, setQuery] = useState("");
  const [selectedHandle, setSelectedHandle] = useState<string | null>(null);
  const [removedByAccount, setRemovedByAccount] = useState<
    Record<string, string[]>
  >({});
  const [menuState, setMenuState] = useState<{
    x: number;
    y: number;
    rowId: string;
    handle: string;
  } | null>(null);

  const visibleRelationships = useMemo(() => {
    const removed = new Set(removedByAccount[snapshot.accountId] ?? []);
    if (removed.size === 0) return snapshot.relationships;
    return snapshot.relationships.filter((r) => !removed.has(r.id));
  }, [snapshot.relationships, snapshot.accountId, removedByAccount]);

  const followingCount = useMemo(
    () =>
      visibleRelationships.filter(
        (r) => r.kind === "following" || r.kind === "mutual",
      ).length,
    [visibleRelationships],
  );

  const followersCount = useMemo(
    () =>
      visibleRelationships.filter(
        (r) => r.kind === "follower" || r.kind === "mutual",
      ).length,
    [visibleRelationships],
  );

  const mutualCount = useMemo(
    () => visibleRelationships.filter((r) => r.kind === "mutual").length,
    [visibleRelationships],
  );

  const filteredRows = useMemo(
    () => filterRelationships(visibleRelationships, filter, query),
    [visibleRelationships, filter, query],
  );

  const filterButtons: { id: V2RelationshipFilter; label: string }[] = [
    {
      id: "all",
      label: `${copy.v2Flow.filterAll} (${visibleRelationships.length})`,
    },
    {
      id: "following",
      label: `${copy.v2Flow.filterFollowing} (${followingCount})`,
    },
    {
      id: "followers",
      label: `${copy.v2Flow.filterFollowers} (${followersCount})`,
    },
    {
      id: "mutual",
      label: `${copy.v2Flow.filterMutual} (${mutualCount})`,
    },
  ];

  const freshnessLabel = {
    Current: isAr ? "حديث" : "Current",
    Stale: isAr ? "قديم" : "Stale",
  };
  const relationLabel = {
    mutual: copy.v2Flow.relMutual,
    following: copy.v2Flow.relFollowing,
    follower: copy.v2Flow.relFollower,
  };

  return (
    <div
      className="flex h-full w-full flex-col gap-4 p-6"
      data-testid="v2-personal-dashboard"
    >
      <V2Header
        copy={copy}
        title={copy.v2Flow.dashboardTitle}
        subtitle={<Ltr>@{snapshot.handle}</Ltr>}
        profile={profile}
        onBack={onBack}
        onExit={onSwitchProfile}
        actions={
          <Button
            variant="primary"
            onClick={onOpenLayers}
            leftIcon={<Layers className="h-4 w-4" aria-hidden="true" />}
          >
            {copy.v2Flow.openLayersButton}
          </Button>
        }
      />

      <div className="v2-card flex min-h-0 flex-1 flex-col rounded-2xl">
        <div className="grid grid-cols-3 gap-3 p-5 pb-0">
          <V2Stat
            label={copy.v2Flow.kpiFollowing}
            value={<Ltr>{snapshot.followingCount.toLocaleString("en-US")}</Ltr>}
          />
          <V2Stat
            label={copy.v2Flow.kpiFollowers}
            value={<Ltr>{snapshot.followersCount.toLocaleString("en-US")}</Ltr>}
          />
          <V2Stat accent label={copy.v2Flow.kpiMutual} value={mutualCount} />
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 p-5">
          <V2Segmented
            label={copy.v2Flow.colRelation}
            value={filter}
            options={filterButtons}
            onChange={setFilter}
          />
          <div className="relative w-64">
            <Search
              className="pointer-events-none absolute inset-y-0 end-3 my-auto h-4 w-4 text-muted-foreground"
              aria-hidden="true"
            />
            <Input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={copy.v2Flow.searchHandlesPlaceholder}
              aria-label={copy.v2Flow.searchHandlesPlaceholder}
              className="pe-9"
            />
          </div>
        </div>

        {filteredRows.length === 0 ? (
          <V2Empty
            icon={query ? <Search /> : <Users />}
            title={
              query
                ? isAr
                  ? "لا نتائج لهذا البحث"
                  : "No matches for this search"
                : isAr
                  ? "لا توجد حسابات في هذه القائمة"
                  : "No accounts in this list"
            }
            hint={
              query || visibleRelationships.length > 0
                ? undefined
                : isAr
                  ? "اسحب المتابعين والمتابَعين من شاشة المعاينة ليظهروا هنا."
                  : "Fetch followers and following from the preview screen to see them here."
            }
          />
        ) : (
          <div className="min-h-0 flex-1 overflow-y-auto px-5 pb-5">
            <table className="w-full border-separate border-spacing-0 text-start text-sm">
              <thead className="text-2xs text-muted-foreground">
                <tr>
                  <th scope="col" className="px-4 py-2 text-start font-medium">
                    {copy.v2Flow.colAccount}
                  </th>
                  <th scope="col" className="px-4 py-2 text-start font-medium">
                    {copy.v2Flow.colRelation}
                  </th>
                  <th scope="col" className="px-4 py-2 text-start font-medium">
                    {copy.v2Flow.colPlatformFreshness}
                  </th>
                  <th scope="col" className="px-4 py-2 text-end font-medium">
                    {copy.v2Flow.colAction}
                  </th>
                </tr>
              </thead>
              <tbody>
                {filteredRows.map((row) => (
                  <tr
                    key={row.id}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      setMenuState({
                        x: e.clientX,
                        y: e.clientY,
                        rowId: row.id,
                        handle: row.handle,
                      });
                    }}
                    className={cn(
                      "transition-colors [&>td]:px-3 [&>td]:py-2 [&>td:first-child]:rounded-s-md [&>td:last-child]:rounded-e-md",
                      selectedHandle === row.handle
                        ? "bg-ring/15"
                        : "hover:bg-fill",
                    )}
                  >
                    <td className="font-mono-code font-medium text-foreground">
                      <span className="flex items-center gap-3">
                        <V2ProfileAvatar
                          initial={row.handle.slice(0, 1).toUpperCase()}
                          tint={profile.avatarTint}
                          alt=""
                          sizeClass="h-11 w-11 rounded-sm"
                          textClass="font-display text-sm font-semibold text-foreground"
                        />
                        <Ltr>@{row.handle}</Ltr>
                      </span>
                    </td>
                    <td>
                      <V2Badge
                        tone={row.kind === "mutual" ? "accent" : "neutral"}
                      >
                        {relationLabel[row.kind]}
                      </V2Badge>
                    </td>
                    <td
                      className={
                        row.freshness === "Stale"
                          ? "text-warn"
                          : "text-muted-foreground"
                      }
                    >
                      {row.platform === "instagram" ? "Instagram" : "TikTok"} ·{" "}
                      {freshnessLabel[row.freshness]}
                    </td>
                    <td className="text-end">
                      <Button
                        size="sm"
                        variant="ghost"
                        className="text-ice"
                        aria-label={`${copy.v2Flow.viewAccountButton} ${row.handle}`}
                        onClick={() => setSelectedHandle(row.handle)}
                      >
                        {copy.v2Flow.viewAccountButton}
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {selectedHandle && (
        <div
          className="v2-tint flex items-center justify-between gap-3 rounded-xl py-2.5 ps-4 pe-2 text-xs"
          data-testid="v2-selected-account-card"
        >
          <div className="flex flex-wrap items-center gap-3">
            <Ltr className="font-mono-code font-medium text-foreground">
              @{selectedHandle}
            </Ltr>
            <span className="text-ice">
              {copy.layers.provenanceHeading}: <Ltr>@{snapshot.handle}</Ltr>
            </span>
          </div>
          <Button
            variant="icon"
            size="sm"
            onClick={() => setSelectedHandle(null)}
            aria-label={copy.storage.cancelButton}
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </Button>
        </div>
      )}

      <V2ContextMenu
        open={menuState !== null}
        x={menuState?.x ?? 0}
        y={menuState?.y ?? 0}
        dir={copy.dir}
        items={
          menuState
            ? [
                {
                  id: "view-account",
                  label: copy.v2Flow.viewAccountButton,
                  icon: <Eye className="h-3.5 w-3.5" aria-hidden="true" />,
                  onSelect: () => setSelectedHandle(menuState.handle),
                },
                {
                  id: "remove-from-list",
                  label: copy.v2Flow.removeFromList,
                  icon: <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />,
                  danger: true,
                  onSelect: () => {
                    setRemovedByAccount((prev) => {
                      const current = prev[snapshot.accountId] ?? [];
                      if (current.includes(menuState.rowId)) return prev;
                      return {
                        ...prev,
                        [snapshot.accountId]: [...current, menuState.rowId],
                      };
                    });
                    if (selectedHandle === menuState.handle) {
                      setSelectedHandle(null);
                    }
                  },
                },
              ]
            : []
        }
        onClose={() => setMenuState(null)}
      />
    </div>
  );
}
