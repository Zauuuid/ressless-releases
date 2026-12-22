import { useCallback, useEffect, useMemo, useState } from "react";
import type { LayersMessages } from "../../i18n/types";
import {
  desktopApi,
  type AccountDto,
  type AccountIntelligenceDossierDto,
  type AccountSideStateDto,
  type InvestigationDto,
  type InvestigationSideDto,
  type LayersDashboardDto,
} from "../../shared/api/desktopApi";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { Input, Select, Textarea } from "../../shared/ui/Input";
import { Surface } from "../../shared/ui/Surface";
import { LayersGraph } from "./LayersGraph";

interface LayersViewProps {
  copy: LayersMessages;
  selectedInvestigation: InvestigationDto | null;
  accounts: AccountDto[];
}

export function LayersView({
  copy,
  selectedInvestigation,
  accounts,
}: LayersViewProps) {
  const [dashboard, setDashboard] = useState<LayersDashboardDto | null>(null);
  const [dossier, setDossier] = useState<AccountIntelligenceDossierDto | null>(
    null,
  );
  const [selectedAccountId, setSelectedAccountId] = useState<string>("");
  const [activeTab, setActiveTab] = useState<"explorer" | "graph">("explorer");
  const [sideFilter, setSideFilter] = useState<"all" | InvestigationSideDto>(
    "all",
  );
  const [depthFilter, setDepthFilter] = useState<string>("all");
  const [statusMessage, setStatusMessage] = useState<string>("");
  const [errorMessage, setErrorMessage] = useState<string>("");

  // Initialize form
  const [targetAccountId, setTargetAccountId] = useState<string>(
    accounts[0]?.id ?? "",
  );
  const [investigatorAccountId, setInvestigatorAccountId] = useState<string>(
    accounts[1]?.id ?? accounts[0]?.id ?? "",
  );
  const [maxTargetDepth, setMaxTargetDepth] = useState<number>(3);
  const [maxInvestigatorDepth, setMaxInvestigatorDepth] = useState<number>(3);
  const [desiredPathCount, setDesiredPathCount] = useState<number>(3);
  const [stopOnFirstPath, setStopOnFirstPath] = useState<boolean>(false);

  // Official Export Import form
  const [exportPlatform, setExportPlatform] = useState<"instagram" | "tiktok">(
    "instagram",
  );
  const [exportRootAccountId, setExportRootAccountId] = useState<string>(
    accounts[0]?.id ?? "",
  );
  const [exportSide, setExportSide] = useState<InvestigationSideDto>("target");
  const [exportFileName, setExportFileName] =
    useState<string>("following.json");
  const [exportJsonText, setExportJsonText] = useState<string>("");

  // Annotation form
  const [noteInput, setNoteInput] = useState<string>("");
  const [tagsInput, setTagsInput] = useState<string>("");
  const [userPriorityInput, setUserPriorityInput] = useState<number>(0);
  const [isExcludedInput, setIsExcludedInput] = useState<boolean>(false);

  const loadDashboard = useCallback(async () => {
    if (!selectedInvestigation) {
      setDashboard(null);
      return;
    }
    try {
      const data = await desktopApi.layersGetDashboard(
        selectedInvestigation.id,
      );
      setDashboard(data);
      setErrorMessage("");
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  }, [selectedInvestigation]);

  useEffect(() => {
    void loadDashboard();
  }, [loadDashboard]);

  useEffect(() => {
    if (accounts.length > 0) {
      setTargetAccountId((prev) => prev || accounts[0].id);
      setInvestigatorAccountId(
        (prev) => prev || accounts[1]?.id || accounts[0].id,
      );
      setExportRootAccountId((prev) => prev || accounts[0].id);
    }
  }, [accounts]);

  const handleSelectAccount = async (accountId: string) => {
    if (!selectedInvestigation) return;
    setSelectedAccountId(accountId);
    try {
      const d = await desktopApi.layersGetAccountDossier(
        selectedInvestigation.id,
        accountId,
      );
      setDossier(d);
      setNoteInput(d.annotation?.note ?? "");
      setTagsInput((d.annotation?.tags ?? []).join(", "));
      setUserPriorityInput(d.annotation?.userPriority ?? 0);
      setIsExcludedInput(d.annotation?.isExcluded ?? false);
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleInitialize = async () => {
    if (!selectedInvestigation || !targetAccountId || !investigatorAccountId) {
      return;
    }
    try {
      const data = await desktopApi.layersInitializeInvestigation({
        investigationId: selectedInvestigation.id,
        targetAccountId,
        investigatorAccountId,
        maxTargetDepth,
        maxInvestigatorDepth,
        desiredPathCount,
        stopOnFirstPath,
      });
      setDashboard(data);
      setErrorMessage("");
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleImportExport = async () => {
    if (
      !selectedInvestigation ||
      !exportRootAccountId ||
      !exportFileName.trim() ||
      !exportJsonText.trim()
    ) {
      return;
    }
    try {
      const res = await desktopApi.layersImportOfficialExport({
        investigationId: selectedInvestigation.id,
        platform: exportPlatform,
        rootAccountId: exportRootAccountId,
        side: exportSide,
        files: [
          {
            fileName: exportFileName.trim(),
            content: exportJsonText,
          },
        ],
      });
      setStatusMessage(`${copy.importSuccessPrefix} ${res.recordsIngested}`);
      setErrorMessage("");
      await loadDashboard();
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveAnnotation = async () => {
    if (!selectedInvestigation || !selectedAccountId) return;
    try {
      const tags = tagsInput
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean);
      await desktopApi.layersUpsertAnnotation({
        investigationId: selectedInvestigation.id,
        accountId: selectedAccountId,
        note: noteInput.trim() ? noteInput.trim() : null,
        tags,
        userPriority: userPriorityInput,
        isExcluded: isExcludedInput,
      });
      setStatusMessage(copy.annotationSavedStatus);
      await handleSelectAccount(selectedAccountId);
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleGenerateReport = async (format: "json" | "html" | "pdf") => {
    if (!selectedInvestigation) return;
    try {
      const artifact = await desktopApi.layersGenerateReport(
        selectedInvestigation.id,
        format,
      );
      setStatusMessage(`${copy.reportSavedPrefix} ${artifact.fileName}`);
      setErrorMessage("");
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const filteredSides = useMemo<AccountSideStateDto[]>(() => {
    if (!dashboard) return [];
    const combined =
      sideFilter === "target"
        ? dashboard.targetSideStates
        : sideFilter === "investigator"
          ? dashboard.investigatorSideStates
          : [
              ...dashboard.targetSideStates,
              ...dashboard.investigatorSideStates,
            ];

    return combined.filter((item) =>
      depthFilter === "all" ? true : item.minDepth === Number(depthFilter),
    );
  }, [dashboard, sideFilter, depthFilter]);

  if (!selectedInvestigation) {
    return (
      <Surface className="p-[var(--space-6)]">
        <h2 className="type-heading text-[var(--foreground)]">
          {copy.heading}
        </h2>
        <p className="mt-[var(--space-2)] text-sm text-[var(--muted-foreground)]">
          {copy.noInvestigationSelected}
        </p>
      </Surface>
    );
  }

  return (
    <div className="flex flex-col gap-[var(--space-4)]">
      <div className="flex flex-wrap items-center justify-between gap-[var(--space-3)]">
        <h2 className="type-heading text-[var(--foreground)]">
          {copy.heading}
        </h2>
        {statusMessage && (
          <span className="rounded-[var(--radius-full)] border border-[var(--primary)]/40 bg-[var(--primary)]/15 px-[var(--space-3)] py-1 text-xs text-[var(--foreground)]">
            {statusMessage}
          </span>
        )}
      </div>

      {errorMessage && (
        <div
          role="alert"
          className="rounded-[var(--radius-md)] border border-[var(--destructive)] bg-[var(--destructive)]/15 p-[var(--space-3)] text-sm text-[var(--foreground)]"
        >
          {errorMessage}
        </div>
      )}

      {/* KPI Strip */}
      {dashboard && (
        <div className="grid grid-cols-2 gap-[var(--space-3)] md:grid-cols-4 lg:grid-cols-7">
          <Surface className="p-[var(--space-3)]">
            <div className="text-xs text-[var(--muted-foreground)]">
              {copy.kpiDiscoveredAccounts}
            </div>
            <div className="mt-1 text-xl font-semibold text-[var(--foreground)]">
              {dashboard.totalDiscoveredAccounts}
            </div>
          </Surface>
          <Surface className="p-[var(--space-3)]">
            <div className="text-xs text-[var(--muted-foreground)]">
              {copy.kpiRelationships}
            </div>
            <div className="mt-1 text-xl font-semibold text-[var(--foreground)]">
              {dashboard.totalRelationships}
            </div>
          </Surface>
          <Surface className="p-[var(--space-3)]">
            <div className="text-xs text-[var(--muted-foreground)]">
              {copy.kpiDirectedPaths}
            </div>
            <div className="mt-1 text-xl font-semibold text-[var(--primary)]">
              {dashboard.directedPaths.length}
            </div>
          </Surface>
          <Surface className="p-[var(--space-3)]">
            <div className="text-xs text-[var(--muted-foreground)]">
              {copy.kpiProximityPaths}
            </div>
            <div className="mt-1 text-xl font-semibold text-[var(--chart-4)]">
              {dashboard.proximityPaths.length}
            </div>
          </Surface>
          <Surface className="p-[var(--space-3)]">
            <div className="text-xs text-[var(--muted-foreground)]">
              {copy.kpiTargetDepth}
            </div>
            <div className="mt-1 text-xl font-semibold text-[var(--foreground)]">
              {dashboard.maxTargetDepthReached}
            </div>
          </Surface>
          <Surface className="p-[var(--space-3)]">
            <div className="text-xs text-[var(--muted-foreground)]">
              {copy.kpiInvestigatorDepth}
            </div>
            <div className="mt-1 text-xl font-semibold text-[var(--foreground)]">
              {dashboard.maxInvestigatorDepthReached}
            </div>
          </Surface>
          <Surface className="p-[var(--space-3)]">
            <div className="text-xs text-[var(--muted-foreground)]">
              {copy.kpiExpandedPending}
            </div>
            <div className="mt-1 text-xl font-semibold text-[var(--foreground)]">
              {dashboard.expandedCount} / {dashboard.pendingCount}
            </div>
          </Surface>
        </div>
      )}

      {/* Initialize + Official Export Importer */}
      <div className="grid gap-[var(--space-4)] lg:grid-cols-2">
        <Surface className="p-[var(--space-4)]">
          <h3 className="text-sm font-semibold text-[var(--foreground)]">
            {copy.initializeHeading}
          </h3>
          <div className="mt-[var(--space-3)] grid gap-[var(--space-3)] sm:grid-cols-2">
            <label className="flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
              {copy.targetAccountLabel}
              <Select
                value={targetAccountId}
                onChange={(e) => setTargetAccountId(e.target.value)}
              >
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.primaryHandle ?? a.displayName ?? a.id}
                  </option>
                ))}
              </Select>
            </label>
            <label className="flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
              {copy.investigatorAccountLabel}
              <Select
                value={investigatorAccountId}
                onChange={(e) => setInvestigatorAccountId(e.target.value)}
              >
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.primaryHandle ?? a.displayName ?? a.id}
                  </option>
                ))}
              </Select>
            </label>
            <label className="flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
              {copy.maxTargetDepthLabel}
              <Input
                type="number"
                min={1}
                max={8}
                value={maxTargetDepth}
                onChange={(e) => setMaxTargetDepth(Number(e.target.value) || 1)}
              />
            </label>
            <label className="flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
              {copy.maxInvestigatorDepthLabel}
              <Input
                type="number"
                min={1}
                max={8}
                value={maxInvestigatorDepth}
                onChange={(e) =>
                  setMaxInvestigatorDepth(Number(e.target.value) || 1)
                }
              />
            </label>
            <label className="flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
              {copy.desiredPathsLabel}
              <Input
                type="number"
                min={1}
                max={20}
                value={desiredPathCount}
                onChange={(e) =>
                  setDesiredPathCount(Number(e.target.value) || 1)
                }
              />
            </label>
            <label className="flex items-center gap-2 pt-4 text-xs text-[var(--foreground)]">
              <input
                type="checkbox"
                checked={stopOnFirstPath}
                onChange={(e) => setStopOnFirstPath(e.target.checked)}
              />
              {copy.stopOnFirstPathLabel}
            </label>
          </div>
          <div className="mt-[var(--space-3)]">
            <Button onClick={() => void handleInitialize()}>
              {copy.initializeButton}
            </Button>
          </div>
        </Surface>

        <Surface className="p-[var(--space-4)]">
          <h3 className="text-sm font-semibold text-[var(--foreground)]">
            {copy.importExportHeading}
          </h3>
          <div className="mt-[var(--space-3)] grid gap-[var(--space-3)] sm:grid-cols-2">
            <label className="flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
              {copy.platformLabel}
              <Select
                value={exportPlatform}
                onChange={(e) =>
                  setExportPlatform(
                    e.target.value === "tiktok" ? "tiktok" : "instagram",
                  )
                }
              >
                <option value="instagram">Instagram</option>
                <option value="tiktok">TikTok</option>
              </Select>
            </label>
            <label className="flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
              {copy.sideLabel}
              <Select
                value={exportSide}
                onChange={(e) =>
                  setExportSide(
                    e.target.value === "investigator"
                      ? "investigator"
                      : "target",
                  )
                }
              >
                <option value="target">{copy.sideTarget}</option>
                <option value="investigator">{copy.sideInvestigator}</option>
              </Select>
            </label>
            <label className="flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
              {copy.rootAccountLabel}
              <Select
                value={exportRootAccountId}
                onChange={(e) => setExportRootAccountId(e.target.value)}
              >
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.primaryHandle ?? a.displayName ?? a.id}
                  </option>
                ))}
              </Select>
            </label>
            <label className="flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
              {copy.exportFileNameLabel}
              <Input
                value={exportFileName}
                onChange={(e) => setExportFileName(e.target.value)}
              />
            </label>
          </div>
          <label className="mt-[var(--space-3)] flex flex-col gap-1 text-xs text-[var(--muted-foreground)]">
            {copy.exportJsonLabel}
            <Textarea
              rows={3}
              value={exportJsonText}
              onChange={(e) => setExportJsonText(e.target.value)}
            />
          </label>
          <div className="mt-[var(--space-3)]">
            <Button onClick={() => void handleImportExport()}>
              {copy.importExportButton}
            </Button>
          </div>
        </Surface>
      </div>

      {/* Explorer / Graph View Toggle + Report Export */}
      <div className="flex flex-wrap items-center justify-between gap-[var(--space-2)]">
        <div className="flex gap-[var(--space-2)]">
          <Button
            variant={activeTab === "explorer" ? "primary" : "secondary"}
            size="sm"
            onClick={() => setActiveTab("explorer")}
          >
            {copy.viewExplorerTab}
          </Button>
          <Button
            variant={activeTab === "graph" ? "primary" : "secondary"}
            size="sm"
            onClick={() => setActiveTab("graph")}
          >
            {copy.viewGraphTab}
          </Button>
        </div>
        <div className="flex items-center gap-[var(--space-2)]">
          <span className="text-xs text-[var(--muted-foreground)]">
            {copy.exportReportHeading}:
          </span>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void handleGenerateReport("json")}
          >
            {copy.exportJsonButton}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void handleGenerateReport("html")}
          >
            {copy.exportHtmlButton}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void handleGenerateReport("pdf")}
          >
            {copy.exportPdfButton}
          </Button>
        </div>
      </div>

      {activeTab === "graph" && dashboard && (
        <LayersGraph
          copy={copy}
          dashboard={dashboard}
          selectedAccountId={selectedAccountId}
          onSelectAccount={(id) => void handleSelectAccount(id)}
          onAnnotationSaved={() => void loadDashboard()}
        />
      )}

      {/* Explorer + Dossier */}
      <div className="grid gap-[var(--space-4)] lg:grid-cols-3">
        <Surface className="p-[var(--space-4)] lg:col-span-2">
          <div className="flex flex-wrap items-center justify-between gap-[var(--space-2)]">
            <h3 className="text-sm font-semibold text-[var(--foreground)]">
              {copy.explorerHeading}
            </h3>
            <div className="flex gap-[var(--space-2)]">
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
              <Select
                aria-label="depth-filter"
                value={depthFilter}
                onChange={(e) => setDepthFilter(e.target.value)}
              >
                <option value="all">{copy.depthFilterAll}</option>
                {[0, 1, 2, 3, 4].map((d) => (
                  <option key={d} value={String(d)}>
                    Layer {d}
                  </option>
                ))}
              </Select>
            </div>
          </div>

          <div className="mt-[var(--space-3)] flex flex-col gap-[var(--space-2)]">
            {filteredSides.map((s) => (
              <button
                key={`${s.side}-${s.accountId}`}
                type="button"
                onClick={() => void handleSelectAccount(s.accountId)}
                className="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--border)] bg-[var(--card-elevated)] p-[var(--space-3)] text-start transition hover:border-[var(--primary)]"
              >
                <div>
                  <div className="font-medium text-[var(--foreground)]">
                    <Ltr>{s.accountId}</Ltr>
                  </div>
                  <div className="mt-0.5 text-xs text-[var(--muted-foreground)]">
                    {s.side} · Layer {s.minDepth} · {s.expansionStatus}
                  </div>
                  {s.analyticalReasons.length > 0 && (
                    <div className="mt-1 text-[11px] text-[var(--muted-foreground)]">
                      {s.analyticalReasons.join(" | ")}
                    </div>
                  )}
                </div>
                <div className="text-end">
                  <div className="text-xs text-[var(--muted-foreground)]">
                    {copy.analyticalScoreLabel}
                  </div>
                  <div className="text-sm font-semibold text-[var(--primary)]">
                    {s.analyticalScore}
                  </div>
                </div>
              </button>
            ))}
          </div>
        </Surface>

        {/* Account Intelligence Dossier */}
        <Surface className="p-[var(--space-4)]">
          <h3 className="text-sm font-semibold text-[var(--foreground)]">
            {copy.dossierHeading}
          </h3>
          {!dossier ? (
            <p className="mt-[var(--space-2)] text-xs text-[var(--muted-foreground)]">
              {copy.selectAccountHint}
            </p>
          ) : (
            <div className="mt-[var(--space-3)] flex flex-col gap-[var(--space-3)] text-xs">
              <div>
                <div className="font-semibold text-[var(--foreground)]">
                  <Ltr>
                    {dossier.account.primaryHandle ?? dossier.account.id}
                  </Ltr>
                </div>
                <div className="text-[var(--muted-foreground)]">
                  {dossier.account.platform}
                </div>
              </div>

              <div className="grid grid-cols-2 gap-2">
                <div className="rounded border border-[var(--border)] p-2">
                  <div className="text-[var(--muted-foreground)]">
                    {copy.sideTarget}
                  </div>
                  <div>
                    {dossier.targetSideState
                      ? `L${dossier.targetSideState.minDepth} (${dossier.targetSideState.expansionStatus})`
                      : "—"}
                  </div>
                </div>
                <div className="rounded border border-[var(--border)] p-2">
                  <div className="text-[var(--muted-foreground)]">
                    {copy.sideInvestigator}
                  </div>
                  <div>
                    {dossier.investigatorSideState
                      ? `L${dossier.investigatorSideState.minDepth} (${dossier.investigatorSideState.expansionStatus})`
                      : "—"}
                  </div>
                </div>
              </div>

              <div>
                <div className="font-medium text-[var(--foreground)]">
                  {copy.appearancesHeading}
                </div>
                <div className="text-[var(--muted-foreground)]">
                  {dossier.appearancesInInvestigations.join(", ") || "—"}
                </div>
              </div>

              <div>
                <div className="font-medium text-[var(--foreground)]">
                  {copy.relationshipsHeading} ({dossier.relationships.length})
                </div>
                <ul className="mt-1 space-y-1 text-[var(--muted-foreground)]">
                  {dossier.relationships.slice(0, 5).map((r) => (
                    <li key={r.relationship.id}>
                      {r.relationship.relationshipType} · {r.freshness}
                    </li>
                  ))}
                </ul>
              </div>

              <div className="flex flex-col gap-2 border-t border-[var(--border)] pt-2">
                <label className="flex flex-col gap-1 text-[var(--muted-foreground)]">
                  {copy.noteLabel}
                  <Input
                    value={noteInput}
                    onChange={(e) => setNoteInput(e.target.value)}
                  />
                </label>
                <label className="flex flex-col gap-1 text-[var(--muted-foreground)]">
                  {copy.tagsLabel}
                  <Input
                    value={tagsInput}
                    onChange={(e) => setTagsInput(e.target.value)}
                  />
                </label>
                <label className="flex flex-col gap-1 text-[var(--muted-foreground)]">
                  {copy.userPriorityLabel}
                  <Select
                    value={String(userPriorityInput)}
                    onChange={(e) =>
                      setUserPriorityInput(Number(e.target.value))
                    }
                  >
                    <option value="-1">-1</option>
                    <option value="0">0</option>
                    <option value="1">+1</option>
                  </Select>
                </label>
                <label className="flex items-center gap-2 text-[var(--foreground)]">
                  <input
                    type="checkbox"
                    checked={isExcludedInput}
                    onChange={(e) => setIsExcludedInput(e.target.checked)}
                  />
                  {copy.excludedLabel}
                </label>
                <Button onClick={() => void handleSaveAnnotation()}>
                  {copy.saveAnnotationButton}
                </Button>
              </div>
            </div>
          )}
        </Surface>
      </div>

      {/* Directed vs Proximity Paths + Independent Groups */}
      {dashboard && (
        <div className="grid gap-[var(--space-4)] md:grid-cols-2">
          <Surface className="p-[var(--space-4)]">
            <h3 className="text-sm font-semibold text-[var(--foreground)]">
              {copy.directedPathsHeading} ({dashboard.directedPaths.length})
            </h3>
            {dashboard.directedPaths.length === 0 ? (
              <p className="mt-2 text-xs text-[var(--muted-foreground)]">
                {copy.noPathsYet}
              </p>
            ) : (
              <ul className="mt-2 space-y-2 text-xs">
                {dashboard.directedPaths.map((p) => (
                  <li
                    key={p.id}
                    className="rounded border border-[var(--border)] p-2"
                  >
                    <Ltr>{p.nodes.join(" → ")}</Ltr>
                    <div className="mt-1 text-[var(--muted-foreground)]">
                      {p.hopCount} hops · {p.verificationStatus}
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </Surface>

          <Surface className="p-[var(--space-4)]">
            <h3 className="text-sm font-semibold text-[var(--foreground)]">
              {copy.proximityPathsHeading} ({dashboard.proximityPaths.length})
            </h3>
            {dashboard.proximityPaths.length === 0 ? (
              <p className="mt-2 text-xs text-[var(--muted-foreground)]">
                {copy.noPathsYet}
              </p>
            ) : (
              <ul className="mt-2 space-y-2 text-xs">
                {dashboard.proximityPaths.map((p) => (
                  <li
                    key={p.id}
                    className="rounded border border-[var(--border)] p-2"
                  >
                    <Ltr>{p.nodes.join(" ↔ ")}</Ltr>
                    <div className="mt-1 text-[var(--muted-foreground)]">
                      {p.hopCount} hops · {p.verificationStatus}
                    </div>
                  </li>
                ))}
              </ul>
            )}
            {dashboard.independentGroups.length > 0 && (
              <div className="mt-3 border-t border-[var(--border)] pt-2 text-xs">
                <div className="font-semibold text-[var(--foreground)]">
                  {copy.independentGroupsHeading}
                </div>
                {dashboard.independentGroups.map((g) => (
                  <div key={g.id} className="text-[var(--muted-foreground)]">
                    #{g.groupRank} ({g.pathKind}): {g.pathCount} paths
                  </div>
                ))}
              </div>
            )}
          </Surface>
        </div>
      )}
    </div>
  );
}
