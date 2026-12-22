import type { ReactNode } from "react";

interface MarkdownContentProps {
  content: string;
  className?: string;
}

function renderInline(text: string): ReactNode[] {
  const tokens = text.split(
    /(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\(https?:\/\/[^)]+\)|\*[^*]+\*)/g,
  );
  return tokens.map((tok, idx) => {
    if (!tok) return null;
    if (tok.startsWith("**") && tok.endsWith("**") && tok.length > 4) {
      return (
        <strong key={idx} className="font-medium text-foreground">
          {tok.slice(2, -2)}
        </strong>
      );
    }
    if (tok.startsWith("`") && tok.endsWith("`") && tok.length > 2) {
      return (
        <code
          key={idx}
          dir="ltr"
          className="font-mono-code rounded border border-line bg-inset px-1.5 py-0.5 text-2xs text-ice"
        >
          {tok.slice(1, -1)}
        </code>
      );
    }
    if (tok.startsWith("[") && tok.includes("](") && tok.endsWith(")")) {
      const splitIdx = tok.indexOf("](");
      const label = tok.slice(1, splitIdx);
      const url = tok.slice(splitIdx + 2, -1);
      if (url.startsWith("https://") || url.startsWith("http://")) {
        return (
          <a
            key={idx}
            href={url}
            target="_blank"
            rel="noreferrer noopener"
            className="text-ring underline decoration-ring/40 underline-offset-2 hover:text-ice"
          >
            {label}
          </a>
        );
      }
    }
    if (tok.startsWith("*") && tok.endsWith("*") && tok.length > 2) {
      return (
        <em key={idx} className="italic text-foreground">
          {tok.slice(1, -1)}
        </em>
      );
    }
    return tok;
  });
}

export function MarkdownContent({
  content,
  className = "",
}: MarkdownContentProps) {
  const lines = content.replace(/\r\n/g, "\n").split("\n");
  const blocks: ReactNode[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i += 1;
      continue;
    }

    // Fenced code block
    if (trimmed.startsWith("```")) {
      const codeLines: string[] = [];
      i += 1;
      while (i < lines.length && !lines[i].trim().startsWith("```")) {
        codeLines.push(lines[i]);
        i += 1;
      }
      i += 1;
      blocks.push(
        <pre
          key={`code-${i}`}
          dir="ltr"
          className="font-mono-code overflow-x-auto rounded-xl border border-line bg-inset p-3 text-2xs leading-relaxed text-ice"
        >
          <code>{codeLines.join("\n")}</code>
        </pre>,
      );
      continue;
    }

    // Horizontal rule
    if (/^-{3,}$/.test(trimmed)) {
      blocks.push(<hr key={`hr-${i}`} className="border-line" />);
      i += 1;
      continue;
    }

    // Headings (#, ##, ###)
    if (trimmed.startsWith("### ")) {
      blocks.push(
        <h4 key={`h3-${i}`} className="pt-1 text-xs font-medium text-ice">
          {renderInline(trimmed.slice(4))}
        </h4>,
      );
      i += 1;
      continue;
    }
    if (trimmed.startsWith("## ")) {
      blocks.push(
        <h3
          key={`h2-${i}`}
          className="pt-1 text-sm font-medium text-foreground"
        >
          {renderInline(trimmed.slice(3))}
        </h3>,
      );
      i += 1;
      continue;
    }
    if (trimmed.startsWith("# ")) {
      blocks.push(
        <h2
          key={`h1-${i}`}
          className="pt-1 text-base font-medium text-foreground"
        >
          {renderInline(trimmed.slice(2))}
        </h2>,
      );
      i += 1;
      continue;
    }

    // Bullet list
    if (/^[-*]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*]\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^[-*]\s+/, ""));
        i += 1;
      }
      blocks.push(
        <ul key={`ul-${i}`} className="flex flex-col gap-1.5 ps-1">
          {items.map((item, idx) => (
            <li
              key={idx}
              className="flex items-start gap-2 text-xs font-normal leading-relaxed text-muted-foreground"
            >
              <span
                className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-ring"
                aria-hidden="true"
              />
              <span>{renderInline(item)}</span>
            </li>
          ))}
        </ul>,
      );
      continue;
    }

    // Numbered list
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s+/, ""));
        i += 1;
      }
      blocks.push(
        <ol key={`ol-${i}`} className="flex flex-col gap-1.5 ps-1">
          {items.map((item, idx) => (
            <li
              key={idx}
              className="flex items-start gap-2 text-xs font-normal leading-relaxed text-muted-foreground"
            >
              <span className="font-mono-code shrink-0 text-2xs font-medium text-ring">
                {idx + 1}.
              </span>
              <span>{renderInline(item)}</span>
            </li>
          ))}
        </ol>,
      );
      continue;
    }

    // Paragraph
    blocks.push(
      <p
        key={`p-${i}`}
        className="text-xs font-normal leading-relaxed text-muted-foreground"
      >
        {renderInline(trimmed)}
      </p>,
    );
    i += 1;
  }

  return <div className={`flex flex-col gap-2 ${className}`}>{blocks}</div>;
}
