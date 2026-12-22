import { useCallback, useEffect, useState } from "react";
import {
  Archive,
  CheckCircle2,
  Database,
  HardDrive,
  RotateCcw,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import type { LocaleMessages } from "../../i18n/messages";
import {
  desktopApi,
  type BackupRecordDto,
  type StorageUsageReportDto,
} from "../../shared/api/desktopApi";
import { Button, Ltr, Modal, Surface } from "../../shared/ui";

interface StorageViewProps {
  copy: LocaleMessages["storage"];
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function StorageView({ copy }: StorageViewProps) {
  const [usage, setUsage] = useState<StorageUsageReportDto | null>(null);
  const [backups, setBackups] = useState<BackupRecordDto[]>([]);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [busyAction, setBusyAction] = useState<
    "cleanup" | "backup" | "restore" | "compact" | null
  >(null);
  const [pendingRestore, setPendingRestore] = useState<BackupRecordDto | null>(
    null,
  );
  const [confirmCompactOpen, setConfirmCompactOpen] = useState(false);

  const refresh = useCallback(async () => {
    try {
      const [u, b] = await Promise.all([
        desktopApi.getStorageUsage(),
        desktopApi.listBackups(),
      ]);
      setUsage(u);
      setBackups(b);
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleCleanup = async () => {
    setBusyAction("cleanup");
    setErrorMessage(null);
    try {
      await desktopApi.cleanupDisposableCache();
      setStatusMessage(copy.cleanupDoneStatus);
      await refresh();
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleCreateBackup = async () => {
    setBusyAction("backup");
    setErrorMessage(null);
    try {
      await desktopApi.createBackup();
      setStatusMessage(copy.backupCreatedStatus);
      await refresh();
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleConfirmRestore = async () => {
    if (!pendingRestore) return;
    const targetName = pendingRestore.fileName;
    setPendingRestore(null);
    setBusyAction("restore");
    setErrorMessage(null);
    try {
      await desktopApi.restoreBackup(targetName);
      setStatusMessage(copy.restoreDoneStatus);
      await refresh();
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const handleConfirmCompact = async () => {
    setConfirmCompactOpen(false);
    setBusyAction("compact");
    setErrorMessage(null);
    try {
      const res = await desktopApi.compactDatabase();
      setStatusMessage(
        `${copy.compactDoneStatus} (${formatBytes(res.beforeBytes)} → ${formatBytes(res.afterBytes)})`,
      );
      await refresh();
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyAction(null);
    }
  };

  const pillars = [
    { title: copy.canonicalTitle, body: copy.canonicalBody, Icon: Database },
    { title: copy.cacheTitle, body: copy.cacheBody, Icon: Trash2 },
    { title: copy.backupTitle, body: copy.backupBody, Icon: Archive },
    { title: copy.privacyTitle, body: copy.privacyBody, Icon: ShieldCheck },
  ];

  return (
    <div className="grid gap-[var(--space-5)]">
      {/* Storage Breakdown & Health */}
      <Surface variant="standard" padding="md" ariaLabel={copy.heading}>
        <div className="flex flex-wrap items-center justify-between gap-[var(--space-3)]">
          <div className="flex items-center gap-[var(--space-2)]">
            <HardDrive
              className="h-[var(--icon-md)] w-[var(--icon-md)] text-[var(--chart-4)]"
              aria-hidden="true"
            />
            <h2 className="type-page-title m-0 text-[var(--foreground)]">
              {copy.heading}
            </h2>
          </div>

          {usage && (
            <span className="type-metadata inline-flex items-center gap-[var(--space-1)] rounded-[var(--radius-full)] border border-[var(--primary)]/40 bg-[var(--accent)]/60 px-[var(--space-3)] py-1 text-[var(--chart-5)]">
              <CheckCircle2 className="h-3.5 w-3.5" aria-hidden="true" />
              {usage.integrityOk
                ? copy.integrityOkLabel
                : copy.integrityIssueLabel}
              {" · "}
              <Ltr>
                {usage.journalMode.toUpperCase()} · SQLite {usage.sqliteVersion}
              </Ltr>
            </span>
          )}
        </div>

        {statusMessage && (
          <div
            role="status"
            className="spatial-inset rounded-[var(--radius-md)] border-s-2 border-s-[var(--primary)] p-[var(--space-3)]"
          >
            <span className="type-caption text-[var(--foreground)]">
              {statusMessage}
            </span>
          </div>
        )}

        {errorMessage && (
          <div
            role="alert"
            className="spatial-inset rounded-[var(--radius-md)] border-s-2 border-s-[var(--destructive)] p-[var(--space-3)]"
          >
            <span className="type-caption text-[#f29b9b]">{errorMessage}</span>
          </div>
        )}

        {usage && (
          <div className="grid grid-cols-2 gap-[var(--space-3)] sm:grid-cols-5">
            {[
              {
                label: copy.totalStorageLabel,
                value: formatBytes(usage.totalBytes),
              },
              {
                label: copy.canonicalDbLabel,
                value: formatBytes(usage.canonicalDbBytes + usage.walBytes),
              },
              {
                label: copy.cacheLabel,
                value: formatBytes(usage.cacheBytes),
              },
              {
                label: copy.backupsLabel,
                value: `${formatBytes(usage.backupsBytes)} (${usage.backupCount})`,
              },
              {
                label: copy.exportsLabel,
                value: `${formatBytes(usage.exportsBytes)} (${usage.exportCount})`,
              },
            ].map((metric) => (
              <div
                key={metric.label}
                className="spatial-inset grid gap-[var(--space-1)] rounded-[var(--radius-md)] p-[var(--space-3)]"
              >
                <span className="type-metadata text-[var(--muted-foreground)]">
                  {metric.label}
                </span>
                <Ltr className="type-subheading font-mono-code text-[var(--foreground)]">
                  {metric.value}
                </Ltr>
              </div>
            ))}
          </div>
        )}

        <div className="flex flex-wrap items-center justify-between gap-[var(--space-3)] border-t border-[var(--border)] pt-[var(--space-3)]">
          <span className="type-caption text-[var(--muted-foreground)]">
            {copy.cleanupSafeNote}
          </span>
          <Button
            variant="secondary"
            size="sm"
            loading={busyAction === "cleanup"}
            onClick={handleCleanup}
            leftIcon={<Trash2 className="h-3.5 w-3.5" aria-hidden="true" />}
          >
            {copy.cleanupButton}
          </Button>
        </div>
      </Surface>

      {/* Backups & Explicit Compaction */}
      <div className="grid grid-cols-1 gap-[var(--space-5)] lg:grid-cols-[1.35fr_1fr]">
        <Surface variant="standard" padding="md" ariaLabel={copy.backupTitle}>
          <div className="flex flex-wrap items-center justify-between gap-[var(--space-2)]">
            <div className="flex items-center gap-[var(--space-2)]">
              <Archive
                className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
                aria-hidden="true"
              />
              <h3 className="type-section-title m-0 text-[var(--foreground)]">
                {copy.backupTitle}
              </h3>
            </div>
            <Button
              variant="primary"
              size="sm"
              loading={busyAction === "backup"}
              onClick={handleCreateBackup}
            >
              {copy.createBackupButton}
            </Button>
          </div>

          {backups.length === 0 ? (
            <p className="type-body m-0 text-[var(--muted-foreground)]">
              {copy.noBackupsLabel}
            </p>
          ) : (
            <ul className="m-0 grid list-none gap-[var(--space-2)] p-0">
              {backups.map((b) => (
                <li
                  key={b.fileName}
                  className="surface-interactive flex flex-wrap items-center justify-between gap-[var(--space-3)] rounded-[var(--radius-md)] p-[var(--space-3)]"
                >
                  <div className="grid gap-[var(--space-1)]">
                    <Ltr className="type-label font-mono-code text-[var(--foreground)]">
                      {b.fileName}
                    </Ltr>
                    <div className="type-metadata text-[var(--muted-foreground)]">
                      <Ltr>{formatBytes(b.sizeBytes)}</Ltr>
                    </div>
                  </div>
                  <Button
                    variant="outline"
                    size="sm"
                    loading={busyAction === "restore"}
                    onClick={() => setPendingRestore(b)}
                    leftIcon={
                      <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
                    }
                  >
                    {copy.restoreButton}
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </Surface>

        <Surface
          variant="elevated"
          padding="md"
          ariaLabel={copy.compactHeading}
        >
          <div className="flex items-center gap-[var(--space-2)]">
            <Sparkles
              className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
              aria-hidden="true"
            />
            <h3 className="type-section-title m-0 text-[var(--foreground)]">
              {copy.compactHeading}
            </h3>
          </div>
          <p className="type-caption m-0 text-[var(--muted-foreground)]">
            {copy.compactDescription}
          </p>
          <div>
            <Button
              variant="secondary"
              size="md"
              loading={busyAction === "compact"}
              onClick={() => setConfirmCompactOpen(true)}
            >
              {copy.compactButton}
            </Button>
          </div>
        </Surface>
      </div>

      {/* Storage & Privacy Guarantees */}
      <Surface variant="standard" padding="md" ariaLabel={copy.usageHeading}>
        <div className="grid grid-cols-1 gap-[var(--space-4)] sm:grid-cols-2">
          {pillars.map(({ title, body, Icon }) => (
            <Surface
              key={title}
              as="article"
              variant="interactive"
              padding="md"
              contentClassName="gap-[var(--space-2)]"
            >
              <div className="flex items-center gap-[var(--space-2)]">
                <Icon
                  className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
                  aria-hidden="true"
                />
                <h3 className="type-subheading m-0 text-[var(--foreground)]">
                  {title}
                </h3>
              </div>
              <p className="type-caption m-0 text-[var(--muted-foreground)]">
                {body}
              </p>
            </Surface>
          ))}
        </div>
      </Surface>

      {/* Restore Confirmation Modal */}
      <Modal
        open={Boolean(pendingRestore)}
        onClose={() => setPendingRestore(null)}
        ariaLabel={copy.restoreConfirmTitle}
        size="sm"
      >
        {pendingRestore && (
          <>
            <h3 className="type-section-title m-0 text-[var(--foreground)]">
              {copy.restoreConfirmTitle}
            </h3>
            <p className="type-body m-0 text-[var(--muted-foreground)]">
              <Ltr className="font-mono-code text-[var(--foreground)]">
                {pendingRestore.fileName}
              </Ltr>{" "}
              — {copy.restoreConfirmBody}
            </p>
            <div className="flex flex-wrap gap-[var(--space-2)]">
              <Button
                variant="primary"
                size="md"
                onClick={handleConfirmRestore}
              >
                {copy.restoreConfirmButton}
              </Button>
              <Button
                variant="secondary"
                size="md"
                onClick={() => setPendingRestore(null)}
              >
                {copy.cancelButton}
              </Button>
            </div>
          </>
        )}
      </Modal>

      {/* Compaction Confirmation Modal */}
      <Modal
        open={confirmCompactOpen}
        onClose={() => setConfirmCompactOpen(false)}
        ariaLabel={copy.compactConfirmTitle}
        size="sm"
      >
        <h3 className="type-section-title m-0 text-[var(--foreground)]">
          {copy.compactConfirmTitle}
        </h3>
        <p className="type-body m-0 text-[var(--muted-foreground)]">
          {copy.compactConfirmBody}
        </p>
        <div className="flex flex-wrap gap-[var(--space-2)]">
          <Button variant="primary" size="md" onClick={handleConfirmCompact}>
            {copy.compactConfirmButton}
          </Button>
          <Button
            variant="secondary"
            size="md"
            onClick={() => setConfirmCompactOpen(false)}
          >
            {copy.cancelButton}
          </Button>
        </div>
      </Modal>
    </div>
  );
}
