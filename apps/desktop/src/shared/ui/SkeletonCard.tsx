import { Surface } from "./Surface";

interface SkeletonCardProps {
  lines?: number;
  label?: string;
}

export function SkeletonCard({ lines = 3, label }: SkeletonCardProps) {
  return (
    <Surface
      as="div"
      variant="standard"
      padding="md"
      role="status"
      ariaLabel={label}
    >
      <div className="skeleton-shimmer h-5 w-1/3 rounded-[var(--radius-sm)] bg-[var(--secondary)]" />
      <div className="grid gap-[var(--space-2)]">
        {Array.from({ length: lines }).map((_, idx) => (
          <div
            key={idx}
            className="skeleton-shimmer h-3.5 rounded-[var(--radius-sm)] bg-[var(--muted)]"
            style={{ width: idx === lines - 1 ? "65%" : "100%" }}
          />
        ))}
      </div>
    </Surface>
  );
}
