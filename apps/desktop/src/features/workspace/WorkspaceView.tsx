import { useEffect, useState, type FormEvent } from "react";
import {
  AlertCircle,
  AtSign,
  Info,
  Pause,
  Play,
  Plus,
  Square,
  UserPlus,
  Users,
} from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import { formatLocalizedDate, type LocaleMessages } from "../../i18n";
import type {
  AccountDto,
  DiscoveredAccountDto,
  DiscoveryJobStatusDto,
  InvestigationDto,
  StartDiscoveryInputDto,
  SubjectDto,
} from "../../shared/api/desktopApi";
import { Button, Input, Ltr, Select, Surface, Textarea } from "../../shared/ui";

interface WorkspaceViewProps {
  copy: LocaleMessages["workspace"];
  locale?: SupportedLocale;
  investigation: InvestigationDto | null;
  subjects: SubjectDto[];
  accounts: AccountDto[];
  discoveredAccounts?: DiscoveredAccountDto[];
  jobStatus?: DiscoveryJobStatusDto;
  onAddSubject: (label: string, notes: string) => Promise<void>;
  onAddAccount: (input: {
    platform: string;
    platformAccountId: string;
    primaryHandle: string;
    displayName: string;
  }) => Promise<void>;
  onStartDiscovery?: (
    input: Omit<StartDiscoveryInputDto, "investigationId">,
  ) => Promise<void>;
  onPauseDiscovery?: () => Promise<void>;
  onResumeDiscovery?: () => Promise<void>;
  onCancelDiscovery?: () => Promise<void>;
  onCreateFollowupInvestigation?: (
    title: string,
    accountIds: string[],
  ) => Promise<void>;
}

export function WorkspaceView({
  copy,
  locale = "ar",
  investigation,
  subjects,
  accounts,
  discoveredAccounts = [],
  jobStatus,
  onAddSubject,
  onAddAccount,
  onStartDiscovery,
  onPauseDiscovery,
  onResumeDiscovery,
  onCancelDiscovery,
  onCreateFollowupInvestigation,
}: WorkspaceViewProps) {
  const [subjectLabel, setSubjectLabel] = useState("");
  const [subjectNotes, setSubjectNotes] = useState("");
  const [platform, setPlatform] = useState("instagram");
  const [accountId, setAccountId] = useState("");
  const [handle, setHandle] = useState("");
  const [displayName, setDisplayName] = useState("");

  const [rootAccountId, setRootAccountId] = useState(accounts[0]?.id ?? "");
  const [expansionLevel, setExpansionLevel] = useState("1");
  const [mode, setMode] = useState<"instant" | "refresh" | "full_recheck">(
    "refresh",
  );
  const [sourceKind, setSourceKind] = useState<
    "synthetic_demo" | "manual_import"
  >("synthetic_demo");
  const [importContent, setImportContent] = useState("");
  const [discoveryError, setDiscoveryError] = useState<string | null>(null);
  const [selectedAccountIds, setSelectedAccountIds] = useState<string[]>([]);
  const [followupTitle, setFollowupTitle] = useState("");

  useEffect(() => {
    setRootAccountId(accounts[0]?.id ?? "");
    setDiscoveryError(null);
  }, [investigation?.id, accounts]);

  useEffect(() => {
    setSelectedAccountIds([]);
    setFollowupTitle("");
  }, [investigation?.id]);

  const discoveryState = jobStatus?.status ?? "idle";
  const progressPct = jobStatus?.progressPct ?? 0;

  if (!investigation) {
    return (
      <Surface variant="standard" padding="md">
        <p className="type-body m-0 text-[var(--muted-foreground)]">
          {copy.noInvestigationSelected}
        </p>
      </Surface>
    );
  }

  const handleSubjectSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!subjectLabel.trim()) return;
    await onAddSubject(subjectLabel.trim(), subjectNotes.trim());
    setSubjectLabel("");
    setSubjectNotes("");
  };

  const handleAccountSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!accountId.trim() && !handle.trim()) return;
    await onAddAccount({
      platform,
      platformAccountId: accountId.trim(),
      primaryHandle: handle.trim(),
      displayName: displayName.trim(),
    });
    setAccountId("");
    setHandle("");
    setDisplayName("");
  };

  const statusText = () => {
    switch (discoveryState) {
      case "idle":
        return copy.progressIdle;
      case "running":
        return copy.progressRunning;
      case "paused":
        return copy.progressPaused;
      case "completed":
        return copy.progressCompleted;
      case "cancelled":
        return copy.progressCancelled;
      case "failed":
        return copy.progressFailed;
    }
  };

  return (
    <div className="grid gap-[var(--space-5)]">
      <Surface variant="elevated" padding="md">
        <h2 className="type-page-title m-0 text-[var(--foreground)]">
          {investigation.title}
        </h2>
        {investigation.description && (
          <p className="type-body m-0 text-[var(--muted-foreground)]">
            {investigation.description}
          </p>
        )}
      </Surface>

      <div className="grid grid-cols-1 gap-[var(--space-5)] lg:grid-cols-2">
        <Surface
          variant="standard"
          padding="md"
          ariaLabel={copy.subjectsHeading}
        >
          <div className="flex items-center gap-[var(--space-2)]">
            <Users
              className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
              aria-hidden="true"
            />
            <h3 className="type-section-title m-0 text-[var(--foreground)]">
              {copy.subjectsHeading}
            </h3>
          </div>
          {subjects.length === 0 ? (
            <p className="type-body m-0 text-[var(--muted-foreground)]">
              {copy.emptySubjects}
            </p>
          ) : (
            <ul className="m-0 grid list-none gap-[var(--space-2)] p-0">
              {subjects.map((s) => (
                <li
                  key={s.id}
                  className="spatial-inset rounded-[var(--radius-md)] p-[var(--space-3)]"
                >
                  <strong className="type-subheading block text-[var(--foreground)]">
                    {s.displayLabel}
                  </strong>
                  {s.notes && (
                    <p className="type-caption m-0 mt-[var(--space-1)] text-[var(--muted-foreground)]">
                      {s.notes}
                    </p>
                  )}
                </li>
              ))}
            </ul>
          )}

          <form
            className="grid gap-[var(--space-3)] pt-[var(--space-1)]"
            onSubmit={handleSubjectSubmit}
          >
            <Input
              label={copy.subjectLabelInput}
              type="text"
              size="md"
              required
              value={subjectLabel}
              onChange={(e) => setSubjectLabel(e.target.value)}
            />
            <Input
              label={copy.subjectNotesInput}
              type="text"
              size="md"
              value={subjectNotes}
              onChange={(e) => setSubjectNotes(e.target.value)}
            />
            <div>
              <Button
                type="submit"
                variant="secondary"
                size="md"
                leftIcon={
                  <UserPlus
                    className="h-[var(--icon-sm)] w-[var(--icon-sm)]"
                    aria-hidden="true"
                  />
                }
              >
                {copy.addSubjectButton}
              </Button>
            </div>
          </form>
        </Surface>

        <Surface
          variant="standard"
          padding="md"
          ariaLabel={copy.accountsHeading}
        >
          <div className="flex items-center gap-[var(--space-2)]">
            <AtSign
              className="h-[var(--icon-sm)] w-[var(--icon-sm)] text-[var(--chart-4)]"
              aria-hidden="true"
            />
            <h3 className="type-section-title m-0 text-[var(--foreground)]">
              {copy.accountsHeading}
            </h3>
          </div>
          {accounts.length === 0 ? (
            <p className="type-body m-0 text-[var(--muted-foreground)]">
              {copy.emptyAccounts}
            </p>
          ) : (
            <ul className="m-0 grid list-none gap-[var(--space-2)] p-0">
              {accounts.map((a) => (
                <li
                  key={a.id}
                  className="spatial-inset rounded-[var(--radius-md)] p-[var(--space-3)]"
                >
                  <strong
                    dir="auto"
                    className="type-subheading block text-[var(--foreground)]"
                  >
                    {a.displayName ?? a.primaryHandle ?? a.canonicalKey}
                  </strong>
                  <div className="type-caption text-[var(--muted-foreground)]">
                    <Ltr>
                      {a.platform} · @{a.primaryHandle ?? "—"}
                    </Ltr>
                  </div>
                </li>
              ))}
            </ul>
          )}

          <form
            className="grid gap-[var(--space-3)] pt-[var(--space-1)]"
            onSubmit={handleAccountSubmit}
          >
            <Select
              label={copy.platformInput}
              size="md"
              value={platform}
              onChange={(e) => setPlatform(e.target.value)}
            >
              <option value="instagram">Instagram</option>
              <option value="tiktok">TikTok</option>
              <option value="manual">Manual</option>
            </Select>
            <Input
              label={copy.handleInput}
              type="text"
              size="md"
              value={handle}
              onChange={(e) => setHandle(e.target.value)}
            />
            <Input
              label={copy.accountIdInput}
              type="text"
              size="md"
              value={accountId}
              onChange={(e) => setAccountId(e.target.value)}
            />
            <Input
              label={copy.displayNameInput}
              type="text"
              size="md"
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
            />
            <div>
              <Button
                type="submit"
                variant="secondary"
                size="md"
                leftIcon={
                  <Plus
                    className="h-[var(--icon-sm)] w-[var(--icon-sm)]"
                    aria-hidden="true"
                  />
                }
              >
                {copy.addAccountButton}
              </Button>
            </div>
          </form>
        </Surface>
      </div>

      <Surface
        variant="standard"
        padding="md"
        ariaLabel={copy.discoveryHeading}
      >
        <h3 className="type-section-title m-0 text-[var(--foreground)]">
          {copy.discoveryHeading}
        </h3>
        <div
          className="spatial-inset flex items-start gap-[var(--space-2)] rounded-[var(--radius-md)] border-s-2 border-s-[var(--primary)] p-[var(--space-3)]"
          role="note"
        >
          <Info
            className="mt-0.5 h-[var(--icon-sm)] w-[var(--icon-sm)] shrink-0 text-[var(--chart-4)]"
            aria-hidden="true"
          />
          <span className="type-caption text-[var(--muted-foreground)]">
            {copy.limitationNotice}
          </span>
        </div>

        <div className="grid grid-cols-1 gap-[var(--space-3)] sm:grid-cols-2">
          <Select
            label={copy.rootAccountLabel}
            size="md"
            value={rootAccountId || accounts[0]?.id || ""}
            onChange={(e) => setRootAccountId(e.target.value)}
          >
            {accounts.map((a) => (
              <option key={a.id} value={a.id}>
                {a.displayName ?? a.primaryHandle ?? a.canonicalKey}
              </option>
            ))}
          </Select>

          <Select
            label={copy.expansionLevelLabel}
            size="md"
            value={expansionLevel}
            onChange={(e) => setExpansionLevel(e.target.value)}
          >
            <option value="1">1</option>
            <option value="2">2</option>
            <option value="3">3</option>
          </Select>
        </div>

        <div className="grid grid-cols-1 gap-[var(--space-3)] sm:grid-cols-2">
          <Select
            label={copy.modeLabel}
            size="md"
            value={mode}
            onChange={(e) =>
              setMode(e.target.value as "instant" | "refresh" | "full_recheck")
            }
          >
            <option value="instant">{copy.modeInstant}</option>
            <option value="refresh">{copy.modeRefresh}</option>
            <option value="full_recheck">{copy.modeFullRecheck}</option>
          </Select>

          <Select
            label={copy.dataSourceLabel}
            size="md"
            value={sourceKind}
            onChange={(e) => {
              setSourceKind(
                e.target.value as "synthetic_demo" | "manual_import",
              );
              setDiscoveryError(null);
            }}
          >
            <option value="synthetic_demo">{copy.sourceSyntheticDemo}</option>
            <option value="manual_import">{copy.sourceManualImport}</option>
          </Select>
        </div>

        {sourceKind === "manual_import" && (
          <Textarea
            label={copy.importPayloadLabel}
            placeholder={copy.importPayloadPlaceholder}
            rows={4}
            value={importContent}
            onChange={(e) => setImportContent(e.target.value)}
          />
        )}

        {(discoveryError || jobStatus?.errorMessage) && (
          <div
            role="alert"
            className="spatial-inset flex items-start gap-[var(--space-2)] rounded-[var(--radius-md)] border-s-2 border-s-[var(--destructive)] p-[var(--space-3)] text-[#f29b9b]"
          >
            <AlertCircle
              className="mt-0.5 h-[var(--icon-sm)] w-[var(--icon-sm)] shrink-0"
              aria-hidden="true"
            />
            <span className="type-caption">
              {discoveryError ?? jobStatus?.errorMessage}
            </span>
          </div>
        )}

        <div
          className="h-2.5 w-full overflow-hidden rounded-[var(--radius-full)] border border-[var(--border)] bg-[var(--secondary)]"
          role="progressbar"
          aria-valuenow={progressPct}
          aria-valuemin={0}
          aria-valuemax={100}
        >
          <div
            className="h-full rounded-[var(--radius-full)] bg-[var(--primary)] transition-all duration-[var(--duration-slow)] ease-[var(--ease-standard)]"
            style={{ width: `${progressPct}%` }}
          />
        </div>
        <p className="type-caption m-0 text-[var(--muted-foreground)]">
          {statusText()}
        </p>

        <div className="flex flex-wrap gap-[var(--space-2)]">
          <Button
            variant="primary"
            size="md"
            disabled={accounts.length === 0 || discoveryState === "running"}
            onClick={async () => {
              const targetRoot = rootAccountId || accounts[0]?.id || "";
              if (!targetRoot || !onStartDiscovery) return;
              setDiscoveryError(null);
              try {
                await onStartDiscovery({
                  rootAccountId: targetRoot,
                  mode,
                  maxDepth: Number(expansionLevel) || 1,
                  sourceKind,
                  importFileName:
                    sourceKind === "manual_import"
                      ? importContent.trim().startsWith("[")
                        ? "import.json"
                        : "import.csv"
                      : undefined,
                  importContent:
                    sourceKind === "manual_import" ? importContent : undefined,
                });
              } catch (err) {
                setDiscoveryError(
                  err instanceof Error ? err.message : String(err),
                );
              }
            }}
            leftIcon={<Play className="h-3.5 w-3.5" aria-hidden="true" />}
          >
            {copy.startDiscoveryButton}
          </Button>
          {discoveryState === "running" && onPauseDiscovery && (
            <Button
              variant="secondary"
              size="md"
              onClick={() => void onPauseDiscovery()}
              leftIcon={<Pause className="h-3.5 w-3.5" aria-hidden="true" />}
            >
              {copy.pauseButton}
            </Button>
          )}
          {discoveryState === "paused" && onResumeDiscovery && (
            <Button
              variant="secondary"
              size="md"
              onClick={() => void onResumeDiscovery()}
              leftIcon={<Play className="h-3.5 w-3.5" aria-hidden="true" />}
            >
              {copy.resumeButton}
            </Button>
          )}
          {(discoveryState === "running" || discoveryState === "paused") &&
            onCancelDiscovery && (
              <Button
                variant="destructive"
                size="md"
                onClick={() => void onCancelDiscovery()}
                leftIcon={<Square className="h-3.5 w-3.5" aria-hidden="true" />}
              >
                {copy.cancelButton}
              </Button>
            )}
        </div>
      </Surface>

      <Surface variant="standard" padding="md" ariaLabel={copy.resultsHeading}>
        <h3 className="type-section-title m-0 text-[var(--foreground)]">
          {copy.resultsHeading}
        </h3>
        {discoveredAccounts.length === 0 ? (
          <p className="type-body m-0 text-[var(--muted-foreground)]">
            {copy.emptyResults}
          </p>
        ) : (
          <div className="grid gap-[var(--space-4)]">
            <ul className="m-0 grid list-none gap-[var(--space-2)] p-0">
              {discoveredAccounts.map((item) => {
                const a = item.account;
                const displayLabel =
                  a.displayName ?? a.primaryHandle ?? a.canonicalKey;
                const avatarInitial =
                  displayLabel.trim().charAt(0).toUpperCase() || "?";
                const isChecked = selectedAccountIds.includes(a.id);
                return (
                  <li
                    key={a.id}
                    className="spatial-inset grid gap-[var(--space-1)] rounded-[var(--radius-md)] p-[var(--space-3)]"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-[var(--space-2)]">
                      <div className="flex flex-wrap items-center gap-[var(--space-2)]">
                        {onCreateFollowupInvestigation && (
                          <input
                            type="checkbox"
                            aria-label={`${copy.selectAccountLabel}: ${displayLabel}`}
                            checked={isChecked}
                            onChange={(e) => {
                              setSelectedAccountIds((prev) =>
                                e.target.checked
                                  ? [...prev, a.id]
                                  : prev.filter((id) => id !== a.id),
                              );
                            }}
                          />
                        )}
                        <span
                          aria-hidden="true"
                          className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-full border border-[var(--border-strong)] bg-[var(--secondary)] text-xs font-semibold text-[var(--foreground)]"
                        >
                          {avatarInitial}
                        </span>
                        <strong className="type-subheading text-[var(--foreground)]">
                          {copy.directionFollowing} {displayLabel}
                        </strong>
                        {item.isSynthetic && (
                          <span className="type-metadata rounded-[var(--radius-full)] border border-[var(--border-strong)] bg-[var(--secondary)] px-[var(--space-2)] py-0.5 text-[var(--chart-4)]">
                            {copy.syntheticResultBadge}
                          </span>
                        )}
                      </div>
                    </div>
                    <p className="type-caption m-0 text-[var(--muted-foreground)]">
                      {copy.relationshipNote}
                    </p>
                    <div className="type-metadata flex flex-wrap gap-[var(--space-3)] text-[var(--muted-foreground)]">
                      <span>
                        {copy.sourceLabel}: <Ltr>{item.source}</Ltr>
                      </span>
                      <span>
                        {copy.depthLabel}: {item.discoveredDepth}
                      </span>
                      <span>
                        {copy.lastVerifiedLabel}:{" "}
                        {formatLocalizedDate(item.observedAt, locale)}
                      </span>
                    </div>
                  </li>
                );
              })}
            </ul>

            {onCreateFollowupInvestigation && (
              <form
                className="spatial-inset grid gap-[var(--space-3)] rounded-[var(--radius-md)] p-[var(--space-3)]"
                onSubmit={async (e) => {
                  e.preventDefault();
                  const trimmed = followupTitle.trim();
                  if (!trimmed || selectedAccountIds.length === 0) return;
                  await onCreateFollowupInvestigation(
                    trimmed,
                    selectedAccountIds,
                  );
                  setFollowupTitle("");
                  setSelectedAccountIds([]);
                }}
              >
                <strong className="type-label text-[var(--foreground)]">
                  {copy.followupHeading}
                </strong>
                <div className="flex flex-wrap items-end gap-[var(--space-3)]">
                  <div className="min-w-[220px] flex-1">
                    <Input
                      label={copy.followupTitleInput}
                      type="text"
                      size="md"
                      value={followupTitle}
                      onChange={(e) => setFollowupTitle(e.target.value)}
                    />
                  </div>
                  <Button
                    type="submit"
                    variant="secondary"
                    size="md"
                    disabled={
                      selectedAccountIds.length === 0 || !followupTitle.trim()
                    }
                  >
                    {copy.createFollowupButton}
                  </Button>
                </div>
              </form>
            )}
          </div>
        )}
      </Surface>
    </div>
  );
}
