import type React from "react";

interface BidiProps {
  children: React.ReactNode;
  className?: string;
}

/**
 * Isolates LTR tokens (handles, IDs, versions, English names) inside RTL Arabic text
 * using semantic `<bdi dir="ltr">` + `unicode-bidi: isolate`.
 */
export function Ltr({ children, className }: BidiProps) {
  return (
    <bdi
      dir="ltr"
      className={className ? `bidi-isolate ${className}` : "bidi-isolate"}
    >
      {children}
    </bdi>
  );
}
