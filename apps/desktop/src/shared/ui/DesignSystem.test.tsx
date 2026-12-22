import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Plus } from "lucide-react";
import { Button } from "./Button";
import { Input, Select, Textarea } from "./Input";
import { Modal, Popover, Surface } from "./Surface";

describe("Ressless Design System Core Components", () => {
  it("renders all Button variants, sizes, loading, and disabled states", () => {
    const { rerender } = render(
      <Button variant="primary" size="sm">
        Save
      </Button>,
    );
    const btn = screen.getByRole("button", { name: "Save" });
    expect(btn.getAttribute("data-variant")).toBe("primary");
    expect(btn.getAttribute("data-size")).toBe("sm");

    rerender(
      <Button variant="destructive" size="lg" loading>
        Deleting
      </Button>,
    );
    const loadingBtn = screen.getByRole("button", { name: "Deleting" });
    expect(loadingBtn.getAttribute("aria-busy")).toBe("true");
    expect((loadingBtn as HTMLButtonElement).disabled).toBe(true);

    rerender(
      <Button variant="icon" size="md" aria-label="Add item">
        <Plus />
      </Button>,
    );
    const iconBtn = screen.getByRole("button", { name: "Add item" });
    expect(iconBtn.getAttribute("data-variant")).toBe("icon");
    expect(iconBtn.getAttribute("data-size")).toBe("md");

    for (const variant of ["secondary", "outline", "ghost"] as const) {
      rerender(
        <Button variant={variant} disabled>
          {variant}
        </Button>,
      );
      const disabledBtn = screen.getByRole("button", { name: variant });
      expect((disabledBtn as HTMLButtonElement).disabled).toBe(true);
    }
  });

  it("renders Input, Textarea, and Select with sizes, filled, error, and disabled states", () => {
    const { rerender } = render(
      <Input label="Account Handle" size="sm" value="@ressless" readOnly />,
    );
    const input = screen.getByLabelText("Account Handle");
    expect(input.getAttribute("data-size")).toBe("sm");
    expect(input.getAttribute("data-filled")).toBe("true");

    rerender(
      <Input
        label="Account Handle"
        size="lg"
        value=""
        error="Handle is required"
        readOnly
      />,
    );
    const errInput = screen.getByLabelText("Account Handle");
    expect(errInput.getAttribute("aria-invalid")).toBe("true");
    expect(errInput.getAttribute("data-error")).toBe("true");
    expect(screen.getByRole("alert").textContent).toBe("Handle is required");

    rerender(<Textarea label="Notes" disabled value="Locked" readOnly />);
    expect(
      (screen.getByLabelText("Notes") as HTMLTextAreaElement).disabled,
    ).toBe(true);

    rerender(
      <Select label="Scale" size="md" defaultValue="1">
        <option value="1">100%</option>
      </Select>,
    );
    expect(screen.getByLabelText("Scale").getAttribute("data-size")).toBe("md");
  });

  it("renders Surface variants keeping standard solid and glass selective", () => {
    render(
      <div>
        <Surface variant="standard" ariaLabel="Standard card">
          Standard
        </Surface>
        <Surface variant="elevated" ariaLabel="Elevated card">
          Elevated
        </Surface>
        <Surface variant="glass" ariaLabel="Glass card">
          Glass
        </Surface>
        <Surface variant="interactive" ariaLabel="Interactive card">
          Interactive
        </Surface>
        <Popover ariaLabel="Quick menu">Popover</Popover>
        <Modal open ariaLabel="Confirm modal">
          Modal Body
        </Modal>
      </div>,
    );

    const standard = screen.getByLabelText("Standard card");
    expect(standard.className).toContain("surface-standard");
    expect(standard.className).not.toContain("surface-glass");

    const elevated = screen.getByLabelText("Elevated card");
    expect(elevated.className).toContain("surface-elevated");

    const glass = screen.getByLabelText("Glass card");
    expect(glass.className).toContain("surface-glass");

    const interactive = screen.getByLabelText("Interactive card");
    expect(interactive.className).toContain("surface-interactive");

    expect(
      // an open modal hides everything behind it from assistive tech
      screen.getByRole("dialog", { name: "Quick menu", hidden: true })
        .className,
    ).toContain("surface-popover");
    expect(
      screen
        .getByRole("dialog", { name: "Confirm modal" })
        .querySelector(".surface-modal"),
    ).toBeTruthy();
  });
});
