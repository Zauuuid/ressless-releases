import { useEffect, useState } from "react";
import { AlertTriangle, Download, FileCheck2, History } from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import { formatLocalizedDate, type HistoryMessages } from "../../i18n";
import type {
  AuditEventDto,
  InvestigationDto,
} from "../../shared/api/desktopApi";
import { Button, Ltr, Select, Surface } from "../../shared/ui";
import { cn } from "../../shared/ui/cn";

export interface TimelineEntryView {
  id: string;
  timestamp: string;
  entryType: "snapshot" | "evidence";
  title: string;
  source: string;
  stateKind:
    "changed" | "removed_after_complete_check" | "unavailable" | "unknown";
  contentHash?: string;
  custodyNotes?: string;
}

export const SYNTHETIC_PREVIEW_ENTRIES: TimelineEntryView[] = [
  {
    id: "synth-ev-1",
    timestamp: "2026-12-20T12:00:00Z",
    entryType: "evidence",
    title: "Profile bio observation",
    source: "synthetic_mock",
    stateKind: "changed",
    contentHash:
      "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
    custodyNotes: "Synthetic preview record for UI verification only.",
  },
  {
    id: "synth-snap-1",
    timestamp: "2026-12-20T11:30:00Z",
    entryType: "snapshot",
    title: "Snapshot (1.0.0)",
    source: "manual_user_import",
    stateKind: "unknown",
  },
];

interface HistoryViewProps {
  copy: HistoryMessages;
  locale?: SupportedLocale;
  entries?: TimelineEntryView[];
  isSyntheticPreview?: boolean;
  currentInvestigation?: InvestigationDto | null;
  investigations?: InvestigationDto[];
  auditEvents?: AuditEventDto[];
  onLoadHistoricalRecords?: (investigationId: string) => Promise<{
    timeline: TimelineEntryView[];
    auditEvents: AuditEventDto[];
  }>;
  onExportCompressed?: () => Promise<{
    fileName: string;
    compressedBytes: number;
  } | null>;
}

export function HistoryView({
  copy,
  locale = "ar",
  entries = SYNTHETIC_PREVIEW_ENTRIES,
  isSyntheticPreview = true,
  currentInvestigation = null,
  investigations = [],
  auditEvents = [],
  onLoadHistoricalRecords,
  onExportCompressed,
}: HistoryViewProps) {
  const [scope, setScope] = useState<"current" | "historical">("current");
  const historicalOptions = investigations.filter(
    (inv) => inv.id !== currentInvestigation?.id,
  );
  const [historicalInvId, setHistoricalInvId] = useState<string>(
    historicalOptions[0]?.id ?? "",
  );
  const [historicalEntries, setHistoricalEntries] = useState<
    TimelineEntryView[]
  >([]);
  const [historicalAudit, setHistoricalAudit] = useState<AuditEventDto[]>([]);

  const activeEntries = scope === "current" ? entries : historicalEntries;
  const activeAuditEvents = scope === "current" ? auditEvents : historicalAudit;

  const [selectedId, setSelectedId] = useState<string | null>(
    activeEntries[0]?.id ?? null,
  );
  const [exportStatus, setExportStatus] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);

  useEffect(() => {
    setSelectedId(activeEntries[0]?.id ?? null);
  }, [activeEntries, scope, historicalInvId]);

  useEffect(() => {
    if (scope !== "historical") return;
    const targetId =
      historicalOptions.find((i) => i.id === historicalInvId)?.id ??
      historicalOptions[0]?.id ??
      "";
    if (!targetId) {
      setHistoricalEntries([]);
      setHistoricalAudit([]);
      return;
    }
    if (targetId !== historicalInvId) {
      setHistoricalInvId(targetId);
    }
    if (onLoadHistoricalRecords) {
      let active = true;
      void onLoadHistoricalRecords(targetId).then((res) => {
        if (!active) return;
        setHistoricalEntries(res.timeline);
        setHistoricalAudit(res.auditEvents);
      });
      return () => {
        active = false;
      };
    }
  }, [scope, historicalInvId, historicalOptions, onLoadHistoricalRecords]);

  const selected = activeEntries.find((e) => e.id === selectedId) ?? null;

  const handleExport = async () => {
    if (!onExportCompressed) return;
    setExporting(true);
    try {
      const res = await onExportCompressed();
      if (res) {
        setExportStatus(
          `${copy.exportSuccessStatus} ${res.fileName} (${res.compressedBytes} B)`,
        );
      }
    } finally {
      setExporting(false);
    }
  };

  const stateText = (kind: TimelineEntryView["stateKind"]) => {
    switch (kind) {
      case "changed":
        return copy.stateChanged;
      case "removed_after_complete_check":
        return copy.stateRemovedAfterCompleteCheck;
      case "unavailable":
        return copy.stateUnavailable;
      case "unknown":
        return copy.stateUnknown;
    }
  };

  return (
    <Surface variant="standard" padding="md" ariaLabel={copy.sectionTitle}>
      <div className="flex flex-wrap items-center justify-between gap-[var(--space-2)]">
        <h2 className="type-page-title m-0 text-[var(--foreground)]">
          {copy.sectionTitle}
        </h2>
        <div className="flex flex-wrap items-center gap-[var(--space-2)]">
          {isSyntheticPreview && (
            <span className="type-metadata rounded-[var(--radius-full)] border border-[var(--border-strong)] bg-[var(--secondary)] px-[var(--space-3)] py-1 text-[var(--chart-4)]">
              {copy.syntheticPreviewBadge}
            </span>
          )}
          {onExportCompressed && (
            <Button
              variant="secondary"
              size="sm"
              loading={exporting}
              onClick={handleExport}
              leftIcon={<Download className="h-3.5 w-3.5" aria-hidden="true" />}
            >
              {copy.exportCompressedButton}
            </Button>
          )}
        </div>
      </div>

      {exportStatus && (
        <div
          role="status"
          className="spatial-inset rounded-[var(--radius-md)] border-s-2 border-s-[var(--primary)] p-[var(--space-3)]"
        >
          <span className="type-caption text-[var(--foreground)]">
            {exportStatus}
          </span>
        </div>
      )}

      <div
        className="spatial-inset flex items-start gap-[var(--space-3)] rounded-[var(--radius-md)] border-s-2 border-s-[var(--warning)] p-[var(--space-3)]"
        role="note"
      >
        <AlertTriangle
          className="mt-0.5 h-[var(--icon-sm)] w-[var(--icon-sm)] shrink-0 text-[var(--warning)]"
          aria-hidden="true"
        />
        <div className="grid gap-[var(--space-1)]">
          <strong className="type-label text-[var(--foreground)]">
            {copy.exportWarningTitle}
          </strong>
          <span className="type-caption text-[var(--muted-foreground)]">
            {copy.exportWarningBody}
          </span>
        </div>
      </div>

      {investigations.length > 0 && (
        <div className="flex flex-wrap items-center gap-[var(--space-2)]">
          <Button
            variant={scope === "current" ? "primary" : "secondary"}
            size="sm"
            onClick={() => setScope("current")}
          >
            {copy.currentInvestigationTab}
            {currentInvestigation ? `: ${currentInvestigation.title}` : ""}
          </Button>
          <Button
            variant={scope === "historical" ? "primary" : "secondary"}
            size="sm"
            onClick={() => setScope("historical")}
          >
            {copy.historicalInvestigationsTab}
          </Button>
        </div>
      )}

      {scope === "historical" && (
        <div>
          {historicalOptions.length === 0 ? (
            <p className="type-caption m-0 text-[var(--muted-foreground)]">
              {copy.noHistoricalInvestigations}
            </p>
          ) : (
            <Select
              label={copy.selectHistoricalLabel}
              size="md"
              value={historicalInvId}
              onChange={(e) => setHistoricalInvId(e.target.value)}
            >
              {historicalOptions.map((inv) => (
                <option key={inv.id} value={inv.id}>
                  {inv.title}
                </option>
              ))}
            </Select>
          )}
        </div>
      )}

      {activeEntries.length === 0 ? (
        <p className="type-body m-0 text-[var(--muted-foreground)]">
          {copy.emptyTimeline}
        </p>
      ) : (
        <div className="grid grid-cols-1 gap-[var(--space-4)] md:grid-cols-[1.2fr_1fr]">
          <div className="grid content-start gap-[var(--space-3)]">
            <h3 className="type-section-title m-0 text-[var(--foreground)]">
              {copy.timelineHeading}
            </h3>
            <ul className="m-0 grid list-none gap-[var(--space-2)] p-0">
              {activeEntries.map((entry) => {
                const isSelected = selected?.id === entry.id;
                const formattedDate = formatLocalizedDate(
                  entry.timestamp,
                  locale,
                );
                return (
                  <li key={entry.id}>
                    <button
                      type="button"
                      aria-pressed={isSelected}
                      onClick={() => setSelectedId(entry.id)}
                      className={cn(
                        "grid w-full gap-[var(--space-1)] rounded-[var(--radius-md)] border p-[var(--space-3)] text-start cursor-pointer",
                        "transition-[background-color,border-color] duration-[var(--duration-fast)] ease-[var(--ease-standard)]",
                        isSelected
                          ? "border-[var(--primary)] bg-[var(--accent)]/45 text-[var(--foreground)]"
                          : "border-[var(--border)] bg-[var(--inset-bg)] text-[var(--foreground)] hover:border-[var(--border-strong)] hover:bg-[var(--secondary)]",
                      )}
                    >
                      <strong dir="auto" className="type-subheading">
                        {entry.title}
                      </strong>
                      <div className="type-caption flex flex-wrap gap-[var(--space-3)] text-[var(--muted-foreground)]">
                        <span>
                          {copy.sourceLabel}: <Ltr>{entry.source}</Ltr>
                        </span>
                        <span>
                          {copy.observedAtLabel}: {formattedDate}
                        </span>
                        <span>
                          {copy.stateLabel}: {stateText(entry.stateKind)}
                        </span>
                      </div>
                    </button>
                  </li>
                );
              })}
            </ul>
          </div>

          <Surface
            as="aside"
            variant="elevated"
            padding="md"
            ariaLabel={copy.evidenceDetailHeading}
            contentClassName="gap-[var(--space-2)]"
          >
            <div className="flex items-center gap-[var(--space-2)]">
              <FileCheck2
                className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
                aria-hidden="true"
              />
              <h3 className="type-section-title m-0 text-[var(--foreground)]">
                {copy.evidenceDetailHeading}
              </h3>
            </div>
            {selected ? (
              <>
                <div>
                  <strong dir="auto" className="type-subheading">
                    {selected.title}
                  </strong>
                </div>
                <div className="type-caption text-[var(--muted-foreground)]">
                  {copy.sourceLabel}:{" "}
                  <Ltr className="text-[var(--foreground)]">
                    {selected.source}
                  </Ltr>
                </div>
                <div className="type-caption text-[var(--muted-foreground)]">
                  {copy.observedAtLabel}:{" "}
                  <span className="text-[var(--foreground)]">
                    {formatLocalizedDate(selected.timestamp, locale)}
                  </span>
                </div>
                <div className="type-caption text-[var(--muted-foreground)]">
                  {copy.stateLabel}:{" "}
                  <span className="text-[var(--foreground)]">
                    {stateText(selected.stateKind)}
                  </span>
                </div>
                {(selected.contentHash || selected.custodyNotes) && (
                  <details className="mt-[var(--space-1)] rounded-[var(--radius-sm)] border border-[var(--border)] bg-[var(--inset-bg)] p-[var(--space-3)]">
                    <summary className="type-label cursor-pointer text-[var(--chart-4)]">
                      {copy.technicalDetailsToggle}
                    </summary>
                    <div className="mt-[var(--space-2)] grid gap-[var(--space-2)]">
                      {selected.contentHash && (
                        <div className="grid gap-[var(--space-1)]">
                          <div className="type-metadata text-[var(--muted-foreground)]">
                            {copy.hashLabel}:
                          </div>
                          <Ltr>
                            <code className="hash-code">
                              {selected.contentHash}
                            </code>
                          </Ltr>
                        </div>
                      )}
                      {selected.custodyNotes && (
                        <div className="grid gap-[var(--space-1)]">
                          <div className="type-metadata text-[var(--muted-foreground)]">
                            {copy.custodyNotesLabel}:
                          </div>
                          <span dir="auto" className="type-caption">
                            {selected.custodyNotes}
                          </span>
                        </div>
                      )}
                    </div>
                  </details>
                )}
              </>
            ) : (
              <p className="type-caption m-0 text-[var(--muted-foreground)]">
                {copy.selectEvidenceHint}
              </p>
            )}
          </Surface>
        </div>
      )}

      <div className="grid gap-[var(--space-3)] border-t border-[var(--border)] pt-[var(--space-4)]">
        <div className="flex items-center gap-[var(--space-2)]">
          <History
            className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
            aria-hidden="true"
          />
          <h3 className="type-section-title m-0 text-[var(--foreground)]">
            {copy.auditLogHeading}
          </h3>
        </div>
        {activeAuditEvents.length === 0 ? (
          <p className="type-caption m-0 text-[var(--muted-foreground)]">
            {copy.emptyAuditLog}
          </p>
        ) : (
          <ul className="m-0 grid list-none gap-[var(--space-2)] p-0">
            {activeAuditEvents.map((ev) => (
              <li
                key={ev.id}
                className="spatial-inset grid gap-[var(--space-1)] rounded-[var(--radius-md)] p-[var(--space-3)]"
              >
                <div className="type-label text-[var(--foreground)]">
                  {copy.auditActionLabel}: <Ltr>{ev.action}</Ltr>
                </div>
                <div className="type-caption text-[var(--muted-foreground)]">
                  {copy.auditTimestampLabel}:{" "}
                  {formatLocalizedDate(ev.createdAt, locale)}
                </div>
              </li>
            ))}
          </ul>
        )}
      </div>
    </Surface>
  );
}
