import { useState, type FormEvent } from "react";
import { FolderOpen, Plus, ShieldAlert, Trash2 } from "lucide-react";
import type { LocaleMessages } from "../../i18n/messages";
import type { InvestigationDto } from "../../shared/api/desktopApi";
import { Button, Input, Modal, Surface, Textarea } from "../../shared/ui";

interface InvestigationsViewProps {
  copy: LocaleMessages["investigations"];
  subtitle?: string;
  investigations: InvestigationDto[];
  onCreate: (title: string, description: string) => Promise<void>;
  onOpen: (investigation: InvestigationDto) => void;
  onDelete: (investigationId: string) => Promise<void>;
}

export function InvestigationsView({
  copy,
  subtitle,
  investigations,
  onCreate,
  onOpen,
  onDelete,
}: InvestigationsViewProps) {
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [pendingDelete, setPendingDelete] = useState<InvestigationDto | null>(
    null,
  );

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const trimmed = title.trim();
    if (!trimmed) return;
    await onCreate(trimmed, description.trim());
    setTitle("");
    setDescription("");
  };

  return (
    <div className="grid gap-[var(--space-6)]">
      {/* Page Header */}
      <div className="gsap-reveal flex flex-wrap items-end justify-between gap-[var(--space-4)] border-b border-[var(--border)] pb-[var(--space-4)]">
        <div className="grid gap-[var(--space-1)]">
          <h2 className="type-page-title m-0 text-[var(--foreground)]">
            {copy.heading}
          </h2>
          {subtitle && (
            <p className="type-body m-0 text-[var(--muted-foreground)]">
              {subtitle}
            </p>
          )}
        </div>
      </div>

      <div className="grid grid-cols-1 gap-[var(--space-6)] lg:grid-cols-[1.35fr_1fr]">
        <Surface variant="standard" padding="md" ariaLabel={copy.heading}>
          {investigations.length === 0 ? (
            <p className="type-body m-0 text-[var(--muted-foreground)]">
              {copy.emptyState}
            </p>
          ) : (
            <ul className="m-0 grid list-none gap-[var(--space-3)] p-0">
              {investigations.map((inv) => (
                <li
                  key={inv.id}
                  className="surface-interactive flex flex-wrap items-center justify-between gap-[var(--space-3)] rounded-[var(--radius-md)] p-[var(--space-4)]"
                >
                  <div className="grid gap-[var(--space-1)]">
                    <div className="flex items-center gap-[var(--space-2)]">
                      <strong
                        dir="auto"
                        className="type-subheading text-[var(--foreground)]"
                      >
                        {inv.title}
                      </strong>
                      <span className="type-metadata rounded-[var(--radius-full)] border border-[var(--primary)]/40 bg-[var(--accent)]/60 px-[var(--space-2)] py-0.5 text-[var(--chart-5)]">
                        {copy.activeBadge}
                      </span>
                    </div>
                    {inv.description && (
                      <p
                        dir="auto"
                        className="type-caption m-0 text-[var(--muted-foreground)]"
                      >
                        {inv.description}
                      </p>
                    )}
                  </div>
                  <div className="flex flex-wrap gap-[var(--space-2)]">
                    <Button
                      variant="primary"
                      size="sm"
                      onClick={() => onOpen(inv)}
                      leftIcon={
                        <FolderOpen
                          className="h-3.5 w-3.5"
                          aria-hidden="true"
                        />
                      }
                    >
                      {copy.openButton}
                    </Button>
                    <Button
                      variant="destructive"
                      size="sm"
                      onClick={() => setPendingDelete(inv)}
                      leftIcon={
                        <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                      }
                    >
                      {copy.deleteButton}
                    </Button>
                  </div>
                </li>
              ))}
            </ul>
          )}
        </Surface>

        <Surface variant="glass" padding="md" ariaLabel={copy.createHeading}>
          <h3 className="type-section-title m-0 text-[var(--foreground)]">
            {copy.createHeading}
          </h3>
          <form className="grid gap-[var(--space-3)]" onSubmit={handleSubmit}>
            <Input
              label={copy.titleLabel}
              type="text"
              size="md"
              required
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
            <Textarea
              label={copy.descriptionLabel}
              rows={3}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
            />
            <div>
              <Button
                type="submit"
                variant="primary"
                size="md"
                leftIcon={
                  <Plus
                    className="h-[var(--icon-sm)] w-[var(--icon-sm)]"
                    aria-hidden="true"
                  />
                }
              >
                {copy.createButton}
              </Button>
            </div>
          </form>
        </Surface>
      </div>

      <Modal
        open={Boolean(pendingDelete)}
        onClose={() => setPendingDelete(null)}
        ariaLabel={copy.confirmDeleteTitle}
        size="sm"
      >
        {pendingDelete && (
          <>
            <div className="flex items-center gap-[var(--space-2)] text-[#f29b9b]">
              <ShieldAlert className="h-5 w-5 shrink-0" aria-hidden="true" />
              <h3 className="type-section-title m-0 text-[var(--foreground)]">
                {copy.confirmDeleteTitle}
              </h3>
            </div>
            <p className="type-body m-0 text-[var(--muted-foreground)]">
              <strong className="text-[var(--foreground)]">
                {pendingDelete.title}
              </strong>{" "}
              — {copy.confirmDeleteBody}
            </p>
            <div className="flex flex-wrap gap-[var(--space-2)]">
              <Button
                variant="destructive"
                size="md"
                onClick={async () => {
                  const id = pendingDelete.id;
                  setPendingDelete(null);
                  await onDelete(id);
                }}
              >
                {copy.confirmDeleteButton}
              </Button>
              <Button
                variant="secondary"
                size="md"
                onClick={() => setPendingDelete(null)}
              >
                {copy.cancelButton}
              </Button>
            </div>
          </>
        )}
      </Modal>
    </div>
  );
}
