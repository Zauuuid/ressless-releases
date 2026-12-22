import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { messages } from "../../i18n/messages";
import type {
  AccountDto,
  DiscoveredAccountDto,
  DiscoveryJobStatusDto,
  InvestigationDto,
  SubjectDto,
} from "../../shared/api/desktopApi";
import { WorkspaceView } from "./WorkspaceView";

const sampleInv: InvestigationDto = {
  id: "inv-1",
  title: "Case Alpha",
  description: null,
  status: "active",
  retentionDays: 30,
  createdAt: "2026-12-20T10:00:00Z",
  updatedAt: "2026-12-20T10:00:00Z",
};

const sampleAccount: AccountDto = {
  id: "acc-1",
  platform: "instagram",
  platformAccountId: "100",
  canonicalKey: "instagram:id:100",
  primaryHandle: "alpha",
  displayName: "Alpha",
  createdAt: "2026-12-20T10:00:00Z",
  updatedAt: "2026-12-20T10:00:00Z",
};

const sampleDiscovered: DiscoveredAccountDto[] = [
  {
    account: {
      id: "acc-2",
      platform: "instagram",
      platformAccountId: "200",
      canonicalKey: "instagram:id:200",
      primaryHandle: "beta",
      displayName: "Beta",
      createdAt: "2026-12-20T10:00:00Z",
      updatedAt: "2026-12-20T10:00:00Z",
    },
    discoveredDepth: 1,
    relationshipType: "follows",
    source: "manual_user_import",
    observationState: "observed_present",
    scanCompleteness: "complete",
    observedAt: "2026-12-20T10:00:00Z",
    isSynthetic: false,
  },
];

const sampleSubjects: SubjectDto[] = [];

describe("WorkspaceView", () => {
  it("adds subject/account, runs discovery controls, and avoids graph jargon", async () => {
    const onAddSubject = vi.fn().mockResolvedValue(undefined);
    const onAddAccount = vi.fn().mockResolvedValue(undefined);
    const onStartDiscovery = vi.fn().mockResolvedValue(undefined);
    const onPauseDiscovery = vi.fn().mockResolvedValue(undefined);
    const onResumeDiscovery = vi.fn().mockResolvedValue(undefined);

    const runningStatus: DiscoveryJobStatusDto = {
      runId: "run-1",
      investigationId: "inv-1",
      status: "running",
      progressPct: 50,
      currentDepth: 1,
      accountsDiscovered: 1,
      relationshipsDiscovered: 1,
      requestsUsed: 1,
      queuedJobs: 1,
      stopReason: null,
      sourceId: "manual_user_import",
      errorMessage: null,
    };

    const { container, rerender } = render(
      <WorkspaceView
        copy={messages.en.workspace}
        investigation={sampleInv}
        subjects={sampleSubjects}
        accounts={[sampleAccount]}
        discoveredAccounts={sampleDiscovered}
        onAddSubject={onAddSubject}
        onAddAccount={onAddAccount}
        onStartDiscovery={onStartDiscovery}
        onPauseDiscovery={onPauseDiscovery}
        onResumeDiscovery={onResumeDiscovery}
      />,
    );

    // Ensure no graph jargon appears in user-facing copy
    const fullText = container.textContent ?? "";
    expect(fullText).not.toMatch(/\bBFS\b/i);
    expect(fullText).not.toMatch(/\bNodes\b/);
    expect(fullText).not.toMatch(/\bEdge Type\b/);
    expect(fullText).not.toMatch(/last_seen_at/);

    fireEvent.change(
      screen.getByLabelText(messages.en.workspace.subjectLabelInput),
      { target: { value: "Person One" } },
    );
    fireEvent.click(
      screen.getByRole("button", {
        name: messages.en.workspace.addSubjectButton,
      }),
    );
    await waitFor(() => {
      expect(onAddSubject).toHaveBeenCalledWith("Person One", "");
    });

    fireEvent.click(
      screen.getByRole("button", {
        name: messages.en.workspace.startDiscoveryButton,
      }),
    );
    await waitFor(() => {
      expect(onStartDiscovery).toHaveBeenCalled();
    });

    rerender(
      <WorkspaceView
        copy={messages.en.workspace}
        investigation={sampleInv}
        subjects={sampleSubjects}
        accounts={[sampleAccount]}
        discoveredAccounts={sampleDiscovered}
        jobStatus={runningStatus}
        onAddSubject={onAddSubject}
        onAddAccount={onAddAccount}
        onStartDiscovery={onStartDiscovery}
        onPauseDiscovery={onPauseDiscovery}
        onResumeDiscovery={onResumeDiscovery}
      />,
    );
    expect(
      screen.getByText(messages.en.workspace.progressRunning),
    ).toBeTruthy();

    fireEvent.click(
      screen.getByRole("button", { name: messages.en.workspace.pauseButton }),
    );
    expect(onPauseDiscovery).toHaveBeenCalled();

    rerender(
      <WorkspaceView
        copy={messages.en.workspace}
        investigation={sampleInv}
        subjects={sampleSubjects}
        accounts={[sampleAccount]}
        discoveredAccounts={sampleDiscovered}
        jobStatus={{ ...runningStatus, status: "paused" }}
        onAddSubject={onAddSubject}
        onAddAccount={onAddAccount}
        onStartDiscovery={onStartDiscovery}
        onPauseDiscovery={onPauseDiscovery}
        onResumeDiscovery={onResumeDiscovery}
      />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: messages.en.workspace.resumeButton }),
    );
    expect(onResumeDiscovery).toHaveBeenCalled();
  });
});
