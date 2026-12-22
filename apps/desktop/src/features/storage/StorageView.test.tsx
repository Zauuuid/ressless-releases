import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { messages } from "../../i18n";
import { StorageView } from "./StorageView";

describe("StorageView", () => {
  it("displays local storage breakdown, clears disposable cache safely, creates backup, and confirms compaction", async () => {
    const copy = messages.en.storage;
    render(<StorageView copy={copy} />);

    await waitFor(() => {
      expect(screen.getByText(/Integrity verified/i)).toBeTruthy();
    });

    // Clear disposable cache
    fireEvent.click(screen.getByRole("button", { name: copy.cleanupButton }));
    await waitFor(() => {
      expect(screen.getByRole("status").textContent).toContain(
        copy.cleanupDoneStatus,
      );
    });

    // Create verified backup
    fireEvent.click(
      screen.getByRole("button", { name: copy.createBackupButton }),
    );
    await waitFor(() => {
      expect(screen.getByRole("status").textContent).toContain(
        copy.backupCreatedStatus,
      );
    });

    // Open explicit compaction modal and confirm
    fireEvent.click(screen.getByRole("button", { name: copy.compactButton }));
    const dialog = screen.getByRole("dialog", {
      name: copy.compactConfirmTitle,
    });
    expect(dialog).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: copy.compactConfirmButton }),
    );
    await waitFor(() => {
      expect(screen.getByRole("status").textContent).toContain(
        copy.compactDoneStatus,
      );
    });
  });
});
