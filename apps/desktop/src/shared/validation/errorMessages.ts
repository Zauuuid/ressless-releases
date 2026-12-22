import type { SupportedLocale } from "../../config/app.config";

export interface PaidFallbackPromptInfo {
  guestReason: string;
  provider: string;
  estimatedUsd: number;
}

export function parsePaidFallbackRequired(
  rawError: unknown,
): PaidFallbackPromptInfo | null {
  const msg =
    rawError instanceof Error ? rawError.message : String(rawError ?? "");
  if (!msg.startsWith("PAID_FALLBACK_REQUIRED|")) return null;
  const [
    ,
    guestReason = "guest_unavailable",
    provider = "apify",
    cost = "0.003",
  ] = msg.split("|");
  const parsed = Number.parseFloat(cost);
  return {
    guestReason,
    provider,
    estimatedUsd: Number.isFinite(parsed) ? parsed : 0.003,
  };
}

export function formatFriendlyError(
  rawError: unknown,
  locale: SupportedLocale,
): string {
  const isAr = locale === "ar";
  const msg =
    rawError instanceof Error ? rawError.message : String(rawError ?? "");

  if (msg.includes("INVALID_HANDLE|handle_non_ascii")) {
    return isAr
      ? "اسم المستخدم يجب أن يكون بالإنجليزية فقط بدون أحرف عربية."
      : "Username must contain English letters/digits only (no Arabic characters).";
  }
  if (msg.includes("INVALID_HANDLE|handle_looks_like_url")) {
    return isAr
      ? "أدخل اسم المستخدم فقط بدون رابط الموقع."
      : "Enter the username only, not a full URL.";
  }
  if (msg.includes("INVALID_HANDLE|handle_contains_spaces")) {
    return isAr
      ? "اسم المستخدم لا يجب أن يحتوي على مسافات."
      : "Username must not contain spaces.";
  }
  if (msg.includes("INVALID_HANDLE|")) {
    return isAr
      ? "صيغة اسم المستخدم غير صحيحة. تأكد من كتابته بشكل سليم."
      : "Invalid username format. Check spelling and allowed characters.";
  }
  if (msg.startsWith("ACCOUNT_NOT_FOUND|")) {
    return isAr
      ? "لم يتم العثور على الحساب أو قد يكون محذوفاً."
      : "Account was not found or may be unavailable.";
  }
  if (msg.includes("guest_daily_limit")) {
    return isAr
      ? "خلص حد الجلب المجاني لليوم. ارجع بكرة."
      : "Today's free lookups are used up. Try again tomorrow.";
  }
  if (msg.includes("guest_wait")) {
    return isAr
      ? "انتظر شوي قبل الجلب المجاني مرة ثانية."
      : "Please wait a little before the next free lookup.";
  }
  if (msg.startsWith("GUEST_UNAVAILABLE_NO_PAID_KEY|")) {
    return isAr
      ? "الوضع العام ($0) محجوب حالياً من المنصة ولا يوجد مفتاح API مدفوع مضاف في الإعدادات."
      : "Free Public Guest mode ($0) is blocked by the platform right now and no paid API key is configured.";
  }
  if (msg.startsWith("GITHUB_REPO_NOT_CONFIGURED|")) {
    return isAr
      ? "يرجى إدخال مستودع GitHub بصيغة owner/repo أولاً."
      : "Configure the GitHub repository (owner/repo) first.";
  }
  if (msg.includes("github_repo_not_found")) {
    return isAr
      ? "المستودع غير موجود أو خاص (أضف GitHub Token في الإعدادات إذا كان Private)."
      : "Repository not found or private (add a GitHub Token in settings if private).";
  }
  if (msg.includes("github_auth_or_rate_limited")) {
    return isAr
      ? "تعذر الوصول لـ GitHub بسبب صلاحيات التوكن أو حد الطلبات."
      : "GitHub access denied or rate limited.";
  }
  if (msg.includes("installer_sha256_mismatch")) {
    return isAr
      ? "فشل التحقق من بصمة الأمان SHA-256 لملف التحديث — تم إلغاء التثبيت لحمايتك."
      : "Update security verification (SHA-256) failed. Installation aborted for your safety.";
  }
  if (msg.includes("missing_provider_key") || msg.includes("no key")) {
    return isAr
      ? "مفتاح مزود البيانات غير مضاف. أضفه من الإعدادات ← مفاتيح API."
      : "Provider API key is missing. Add it in Settings -> API Keys.";
  }
  if (msg.includes("rate_limited") || msg.includes("429")) {
    return isAr
      ? "تم إيقاف الطلب مؤقتاً لأن المنصة طلبت التهدئة (Rate Limit)."
      : "Paused due to platform rate limit (429).";
  }
  if (msg.includes("network")) {
    return isAr
      ? "تعذر الاتصال بالشبكة. تأكد من اتصالك بالإنترنت وحاول مرة أخرى."
      : "Network connection error. Check your internet and try again.";
  }

  return msg || (isAr ? "حدث خطأ غير متوقع." : "An unexpected error occurred.");
}
