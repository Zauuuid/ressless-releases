<div align="center">

<img src="apps/desktop/src-tauri/icons/128x128.png" width="96" alt="RessLess logo">

# RessLess

### Watching an account? See what links you to it.

**RessLess maps how public Instagram and TikTok accounts link. Your files stay on your computer.**

[Download for Windows](https://github.com/Zauuuid/ressless-releases/releases/latest) · [العربية](#العربية)

</div>

<img src="assets/layers.svg" width="100%" alt="Illustration of a Level 1 and a Level 2 search">

*Illustration with made-up names.*

## How it works

1. **Add the account** you want to check, and yours if you like.
2. **Pick how far to look:** Level 1 is direct contacts, Level 2 adds their contacts.
3. **Confirm the maximum cost** and start. You can stop at any time.
4. **Read the map**, the links and the lists, or save a report.

## Features

- **Case profiles** — group the Instagram and TikTok accounts of one person.
- **Public profile preview** — name, avatar, bio and counts, when the platform exposes them.
- **Change monitor** — re-checks a profile while its page is open.
- **Free lookups are paced** — a short wait between them, a daily limit, and a pause if the platform refuses.
- **Connections** *(experimental)* — finds links between an account and yours. Saves JSON, HTML or PDF.
- **Cost prompt** — asks before any paid lookup.
- **Arabic and English**, right-to-left and left-to-right.

## Requirements

- Windows 10 or 11 (64-bit).
- Optional, for relationship data: your own API key for Apify, HikerAPI or LamaTok. These services charge you directly.

## Install

1. Download the `setup.exe` file from the [latest release](https://github.com/Zauuuid/ressless-releases/releases/latest).
2. Compare its fingerprint with the SHA-256 in the release notes:
   ```powershell
   Get-FileHash .\RessLess_*_x64-setup.exe
   ```
3. Run it. The installer is not code-signed yet, so Windows SmartScreen may warn you.

Updates are under **Settings → Updates**.

## Privacy

- Data is stored in `%LOCALAPPDATA%\com.ressless.desktop`. The uninstaller asks whether to delete it.
- API keys are kept in Windows Credential Manager.
- The app has no RessLess server. It connects from your computer to Instagram, TikTok, GitHub and the providers you set up.

## Limits

- Searches need your own provider key and can be incomplete: large follower lists are cut. Check real charges in your provider dashboard.
- Public lookups use unofficial access. They can stop working at any time and may break a platform's terms. Look up public accounts only, and follow your local law.

## Build from source

Needs Node.js 24+, pnpm 12, Rust (MSVC) and WebView2.

```powershell
pnpm install
pnpm tauri:dev     # run the app
pnpm check         # all checks and tests
pnpm tauri:build   # build the installer
```

## العربية

### تبي تراقب حساب وتعرف وش يربطك فيه؟

تتابع حساب وتبي تعرف مين المشترك بينكم؟ RessLess يرسم لك الروابط بين حسابات إنستقرام وتيك توك **العامة**، وملفاتك تبقى على جهازك.

**كيف تستخدمه:**

1. أضف الحساب المطلوب، وحسابك لو تبي.
2. اختر مدى البحث: المستوى 1 للمقربين مباشرة، والمستوى 2 يضيف أصحابهم.
3. شوف أعلى تكلفة ووافق، وتقدر توقف البحث بأي وقت.
4. شوف الخريطة والروابط والقوائم، واحفظ التقرير.

ومعه: معاينة الحساب العام ومراقبة تغييراته، بالعربي والإنجليزي.

التثبيت: نزّل ملف `setup.exe` من [آخر إصدار](https://github.com/Zauuuid/ressless-releases/releases/latest). المثبت غير موقّع حالياً، فممكن يطلع تحذير من ويندوز.

تنبيه: البحث يحتاج مفتاحك الخاص من مزود البيانات، والنتائج ممكن تكون ناقصة. الوصول غير رسمي وممكن يخالف شروط المنصات. للحسابات العامة فقط.

## License

Copyright © 2026 RessLess. All rights reserved. No copying, modification or redistribution without written permission.
