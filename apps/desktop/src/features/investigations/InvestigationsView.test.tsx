import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { messages } from "../../i18n/messages";
import type { InvestigationDto } from "../../shared/api/desktopApi";
import { InvestigationsView } from "./InvestigationsView";

const sampleInv: InvestigationDto = {
  id: "inv-1",
  title: "Case One",
  description: "Synthetic test case",
  status: "active",
  retentionDays: 30,
  createdAt: "2026-12-20T10:00:00Z",
  updatedAt: "2026-12-20T10:00:00Z",
};

describe("InvestigationsView", () => {
  it("creates an investigation and opens it", async () => {
    const onCreate = vi.fn().mockResolvedValue(undefined);
    const onOpen = vi.fn();
    const onDelete = vi.fn().mockResolvedValue(undefined);

    render(
      <InvestigationsView
        copy={messages.en.investigations}
        investigations={[sampleInv]}
        onCreate={onCreate}
        onOpen={onOpen}
        onDelete={onDelete}
      />,
    );

    fireEvent.change(
      screen.getByLabelText(messages.en.investigations.titleLabel),
      {
        target: { value: "New Case" },
      },
    );
    fireEvent.click(
      screen.getByRole("button", {
        name: messages.en.investigations.createButton,
      }),
    );

    await waitFor(() => {
      expect(onCreate).toHaveBeenCalledWith("New Case", "");
    });

    fireEvent.click(
      screen.getByRole("button", {
        name: messages.en.investigations.openButton,
      }),
    );
    expect(onOpen).toHaveBeenCalledWith(sampleInv);
  });

  it("requires explicit confirmation before deleting an investigation", async () => {
    const onDelete = vi.fn().mockResolvedValue(undefined);

    render(
      <InvestigationsView
        copy={messages.en.investigations}
        investigations={[sampleInv]}
        onCreate={vi.fn().mockResolvedValue(undefined)}
        onOpen={vi.fn()}
        onDelete={onDelete}
      />,
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: messages.en.investigations.deleteButton,
      }),
    );
    expect(screen.getByRole("dialog")).toBeTruthy();

    // Cancel leaves investigation intact
    fireEvent.click(
      screen.getByRole("button", {
        name: messages.en.investigations.cancelButton,
      }),
    );
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(onDelete).not.toHaveBeenCalled();

    // Confirm triggers deletion
    fireEvent.click(
      screen.getByRole("button", {
        name: messages.en.investigations.deleteButton,
      }),
    );
    fireEvent.click(
      screen.getByRole("button", {
        name: messages.en.investigations.confirmDeleteButton,
      }),
    );

    await waitFor(() => {
      expect(onDelete).toHaveBeenCalledWith("inv-1");
    });
  });
});
