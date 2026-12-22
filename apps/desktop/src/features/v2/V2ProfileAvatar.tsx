import { useState } from "react";
import { cn } from "../../shared/ui/cn";

interface V2ProfileAvatarProps {
  avatarUrl?: string | null;
  initial: string;
  tint: string;
  alt: string;
  sizeClass?: string;
  borderClass?: string;
  textClass?: string;
}

/**
 * Renders a profile's synced social avatar when available, falling back cleanly
 * to the profile initial + neutral tint when absent or when image loading fails.
 */
export function V2ProfileAvatar({
  avatarUrl,
  initial,
  tint,
  alt,
  sizeClass = "h-36 w-36",
  borderClass,
  textClass = "text-4xl font-medium text-foreground",
}: V2ProfileAvatarProps) {
  const [failedUrl, setFailedUrl] = useState<string | null>(null);
  const showImage = Boolean(avatarUrl && avatarUrl !== failedUrl);

  return (
    <div
      className={cn(
        "v2-cover flex shrink-0 items-center justify-center overflow-hidden rounded-full",
        sizeClass,
        borderClass,
        textClass,
      )}
      style={{ backgroundColor: tint }}
    >
      {showImage ? (
        <img
          src={avatarUrl ?? ""}
          alt={alt}
          onError={() => setFailedUrl(avatarUrl ?? null)}
          className="h-full w-full object-cover"
        />
      ) : (
        <span>{initial}</span>
      )}
    </div>
  );
}
