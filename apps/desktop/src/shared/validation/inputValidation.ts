export type ValidationResult =
  | { ok: true; normalized: string }
  | { ok: false; code: string; messageAr: string; messageEn: string };

export function validateSocialHandle(
  platform: "instagram" | "tiktok",
  raw: string,
): ValidationResult {
  const trimmed = raw.trim().replace(/^@+/, "");
  if (!trimmed) {
    return {
      ok: false,
      code: "handle_empty",
      messageAr: "يرجى إدخال اسم المستخدم أولاً.",
      messageEn: "Please enter a username first.",
    };
  }

  if (
    trimmed.includes("http://") ||
    trimmed.includes("https://") ||
    trimmed.includes("/") ||
    trimmed.includes("?")
  ) {
    return {
      ok: false,
      code: "handle_looks_like_url",
      messageAr: "أدخل اسم المستخدم فقط (مثل saad_99) وليس رابطاً كاملاً.",
      messageEn: "Enter only the username (e.g. saad_99), not a full URL.",
    };
  }

  if (/\s/.test(trimmed)) {
    return {
      ok: false,
      code: "handle_contains_spaces",
      messageAr: "اسم المستخدم لا يجب أن يحتوي على مسافات.",
      messageEn: "Username must not contain spaces.",
    };
  }

  if (
    /[\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF]/.test(trimmed) ||
    !/^[\x20-\x7E]+$/.test(trimmed)
  ) {
    return {
      ok: false,
      code: "handle_non_ascii",
      messageAr:
        "اسم المستخدم يجب أن يكون بأحرف إنجليزية وأرقام فقط (مثال: @saad_99) — لا تكتب بالعربي هنا.",
      messageEn:
        "Username must use English letters, digits, dots, or underscores only (e.g. @saad_99).",
    };
  }

  if (!/^[a-zA-Z0-9._]+$/.test(trimmed)) {
    return {
      ok: false,
      code: "handle_invalid_chars",
      messageAr:
        "مسموح فقط بالأحرف الإنجليزية والأرقام والنقطة (.) والشرطة السفلية (_).",
      messageEn:
        "Only English letters, numbers, dots (.), and underscores (_) are allowed.",
    };
  }

  if (
    trimmed.startsWith(".") ||
    trimmed.endsWith(".") ||
    trimmed.includes("..")
  ) {
    return {
      ok: false,
      code: "handle_invalid_dots",
      messageAr:
        "لا يمكن أن يبدأ اسم المستخدم أو ينتهي بنقطة (.) أو يحتوي على نقطتين متتاليتين.",
      messageEn: "Username cannot start/end with a dot (.) or contain '..'.",
    };
  }

  if (platform === "tiktok" && (trimmed.length < 2 || trimmed.length > 24)) {
    return {
      ok: false,
      code: "tiktok_length_2_24",
      messageAr: "اسم مستخدم TikTok يجب أن يكون بين 2 و 24 حرفاً.",
      messageEn: "TikTok username must be between 2 and 24 characters.",
    };
  }

  if (platform === "instagram" && (trimmed.length < 1 || trimmed.length > 30)) {
    return {
      ok: false,
      code: "instagram_length_1_30",
      messageAr: "اسم مستخدم Instagram يجب أن يكون بين 1 و 30 حرفاً.",
      messageEn: "Instagram username must be between 1 and 30 characters.",
    };
  }

  return { ok: true, normalized: trimmed.toLowerCase() };
}

export function validateProfileName(raw: string): ValidationResult {
  const trimmed = raw.trim();
  if (trimmed.length < 2) {
    return {
      ok: false,
      code: "profile_name_short",
      messageAr: "اكتب اسم ملف التحقيق (حرفين على الأقل).",
      messageEn: "Enter a profile name (at least 2 characters).",
    };
  }
  if (trimmed.length > 60) {
    return {
      ok: false,
      code: "profile_name_long",
      messageAr: "اسم ملف التحقيق طويل جداً (الحد الأقصى 60 حرفاً).",
      messageEn: "Profile name is too long (max 60 characters).",
    };
  }
  return { ok: true, normalized: trimmed };
}

export function validateApiKey(raw: string): ValidationResult {
  const trimmed = raw.trim();
  if (trimmed.length < 8) {
    return {
      ok: false,
      code: "api_key_short",
      messageAr: "مفتاح API قصير جداً أو غير مكتمل.",
      messageEn: "API key is too short or incomplete.",
    };
  }
  if (/\s/.test(trimmed)) {
    return {
      ok: false,
      code: "api_key_spaces",
      messageAr: "مفتاح API يجب ألا يحتوي على مسافات.",
      messageEn: "API key must not contain spaces.",
    };
  }
  return { ok: true, normalized: trimmed };
}

export function validateGithubRepo(raw: string): ValidationResult {
  const trimmed = raw.trim().replace(/^\/+|\/+$/g, "");
  if (!/^[a-zA-Z0-9._-]+\/[a-zA-Z0-9._-]+$/.test(trimmed)) {
    return {
      ok: false,
      code: "github_repo_invalid",
      messageAr: "أدخل اسم المستودع بصيغة owner/repo (مثال: saad/ressless).",
      messageEn: "Enter repository in owner/repo format (e.g. saad/ressless).",
    };
  }
  return { ok: true, normalized: trimmed };
}
