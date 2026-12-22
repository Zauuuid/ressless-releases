import { AlertTriangle, Coins } from "lucide-react";
import type { SupportedLocale } from "../../config/app.config";
import { Ltr } from "../../shared/ui/Bidi";
import { Button } from "../../shared/ui/Button";
import { Modal } from "../../shared/ui/Surface";

export interface CostConfirmDetails {
  actionTitle: string;
  targetHandle: string;
  provider: string;
  estimatedRequests: number;
  estimatedUsd: number;
  remainingUsd: number | null;
  reasonNote?: string;
}

interface CostConfirmModalProps {
  open: boolean;
  locale: SupportedLocale;
  details: CostConfirmDetails | null;
  onCancel: () => void;
  onConfirm: () => void;
}

export function CostConfirmModal({
  open,
  locale,
  details,
  onCancel,
  onConfirm,
}: CostConfirmModalProps) {
  if (!details) return null;
  const isAr = locale === "ar";
  const title = isAr ? "تأكيد استهلاك رصيد API" : "Confirm Paid API Spend";

  const rows = [
    { label: isAr ? "الإجراء" : "Action", value: details.actionTitle },
    {
      label: isAr ? "الحساب" : "Account",
      value: (
        <span className="font-mono-code text-ice">
          <Ltr>@{details.targetHandle}</Ltr>
        </span>
      ),
    },
    {
      label: isAr ? "المزود" : "Provider",
      value: <span className="capitalize">{details.provider}</span>,
    },
    {
      label: isAr ? "عدد الطلبات" : "Requests",
      value: <Ltr>{details.estimatedRequests}</Ltr>,
    },
    ...(details.remainingUsd !== null
      ? [
          {
            label: isAr ? "الرصيد المتبقي" : "Remaining credit",
            value: (
              <Ltr className="font-mono-code">
                ${details.remainingUsd.toFixed(2)}
              </Ltr>
            ),
          },
        ]
      : []),
  ];

  return (
    <Modal
      open={open}
      onClose={onCancel}
      ariaLabel={title}
      scopeClassName="v2-theme"
      className="rounded-2xl"
      testId="cost-confirm-modal"
    >
      <div className="flex items-center gap-3">
        <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border border-warn/35 bg-warn/10 text-warn">
          <Coins className="h-5 w-5" aria-hidden="true" />
        </div>
        <div>
          <h3 className="text-base font-semibold">{title}</h3>
          <p className="text-xs text-muted-foreground">
            {isAr
              ? "هذا الإجراء سيستخدم رصيد مزود مدفوع"
              : "This action will consume paid provider credits"}
          </p>
        </div>
      </div>

      <div className="v2-inset mt-1 flex items-baseline justify-between gap-3 px-4 py-3">
        <span className="text-xs text-muted-foreground">
          {isAr ? "التكلفة التقديرية" : "Estimated cost"}
        </span>
        <Ltr className="font-mono-code text-2xl font-medium text-warn">
          ~${details.estimatedUsd.toFixed(3)}
        </Ltr>
      </div>

      <dl className="grid gap-2 px-1 text-xs">
        {rows.map((row) => (
          <div key={row.label} className="flex justify-between gap-6">
            <dt className="shrink-0 text-muted-foreground">{row.label}</dt>
            <dd className="text-end font-medium">{row.value}</dd>
          </div>
        ))}
      </dl>

      {details.reasonNote && (
        <p className="flex items-start gap-2 border-t border-line pt-3 text-xs text-muted-foreground">
          <AlertTriangle
            className="mt-0.5 h-4 w-4 shrink-0 text-warn"
            aria-hidden="true"
          />
          <span>{details.reasonNote}</span>
        </p>
      )}

      <div className="mt-2 grid grid-cols-2 gap-2">
        <Button size="lg" onClick={onCancel}>
          {isAr ? "إلغاء ($0)" : "Cancel ($0)"}
        </Button>
        <Button
          size="lg"
          variant="primary"
          onClick={onConfirm}
          data-testid="cost-confirm-proceed"
        >
          {isAr ? "متابعة وتنفيذ" : "Confirm & Run"}
        </Button>
      </div>
    </Modal>
  );
}
