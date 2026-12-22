import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { MarkdownContent } from "./MarkdownContent";

describe("MarkdownContent", () => {
  it("renders headings, bullets, inline bold/code, and fenced code without raw # or **", () => {
    const md = [
      "## What's New",
      "### Highlights",
      "- **Liquid Glass** UI with `v0.3.0` speed",
      "```text",
      "SHA256_OK",
      "```",
    ].join("\n");

    const { container } = render(<MarkdownContent content={md} />);
    expect(screen.getByRole("heading", { level: 3 }).textContent).toBe(
      "What's New",
    );
    expect(screen.getByRole("heading", { level: 4 }).textContent).toBe(
      "Highlights",
    );
    expect(screen.getByText("Liquid Glass").tagName).toBe("STRONG");
    expect(screen.getByText("v0.3.0").tagName).toBe("CODE");
    expect(screen.getByText("SHA256_OK")).toBeTruthy();
    expect(container.textContent).not.toContain("##");
    expect(container.textContent).not.toContain("**");
  });
});
