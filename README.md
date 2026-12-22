<div align="center">

<img src="apps/desktop/src-tauri/icons/128x128.png" width="96" alt="RessLess logo">

# RessLess

**Map how public Instagram and TikTok accounts connect. Your case files stay on your computer.**

[Download for Windows](https://github.com/Zauuuid/ressless-releases/releases/latest) · [العربية](#العربية)

</div>

## Features

- **Case profiles** — group the Instagram and TikTok accounts of one person.
- **Public profile preview** — name, avatar, bio and counts, when the platform exposes them.
- **Change monitor** — re-checks a profile at random intervals while its page is open.
- **LAYERS** *(experimental)* — looks for connection paths between a target and you. Exports JSON, HTML or PDF.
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

- LAYERS results can be incomplete, and the shown cost can be lower than the real charge. Check your provider dashboard.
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

**ارسم كيف ترتبط حسابات إنستقرام وتيك توك العامة، وملفاتك تبقى على جهازك.**

- ملف لكل شخص يجمع حساباته.
- معاينة الحساب العام، ومراقبة تغييراته طول ما صفحته مفتوحة.
- محرك **LAYERS** (تجريبي) يدور على مسارات الاتصال بينك وبين الهدف.
- يسألك قبل أي طلب مدفوع.
- عربي وإنجليزي.

التثبيت: نزّل ملف `setup.exe` من [آخر إصدار](https://github.com/Zauuuid/ressless-releases/releases/latest). المثبت غير موقّع حالياً، فممكن يطلع تحذير من ويندوز.

تنبيه: النتائج ممكن تكون ناقصة، والتكلفة الفعلية ممكن تزيد عن المعروضة. الوصول غير رسمي وممكن يخالف شروط المنصات. للحسابات العامة فقط.

## License

Copyright © 2026 RessLess. All rights reserved. No copying, modification or redistribution without written permission.
