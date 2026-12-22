<div align="center">

<img src="apps/desktop/src-tauri/icons/128x128.png" width="96" alt="RessLess logo">

# RessLess

**Watching an account? See what links you to it.**

RessLess maps how public Instagram and TikTok accounts connect.<br>
Your case files stay on your computer.

[**Download**](#download) · [How it works](#how-it-works) · [Privacy](#privacy) · [العربية](#العربية)

</div>

<br>

<img src="assets/layers.svg" width="100%" alt="Illustration of a Level 1 and a Level 2 search">

<div align="center"><sub>Illustration with made-up names.</sub></div>

## Download

Get the file for your system from the **[latest release](https://github.com/Zauuuid/ressless-releases/releases/latest)**.

| System | File | Status |
|---|---|---|
| Windows 10 / 11, 64-bit | `RessLess_…_x64-setup.exe` | Stable |
| macOS, Apple silicon and Intel | `RessLess_…_universal.dmg` | Beta |
| Linux, 64-bit (Ubuntu 22.04 or newer) | `RessLess_…_amd64.AppImage` or `.deb` | Beta |

*Beta: the file builds, but it has not been tried on a real machine yet.*

<details open>
<summary><b>Windows</b></summary>

1. Run the `setup.exe` file.
2. If SmartScreen appears, choose **More info → Run anyway**. The installer is not code-signed yet.

Later updates are under **Settings → Updates**.
</details>

<details>
<summary><b>macOS</b></summary>

1. Open the `.dmg` file and drag RessLess to **Applications**.
2. Open it once. macOS blocks it because the app is not notarized.
3. Go to **System Settings → Privacy & Security** and choose **Open Anyway**.

If macOS says the app is damaged, run this in Terminal:

```bash
xattr -cr /Applications/RessLess.app
```

To update, download the new `.dmg` from the releases page.
</details>

<details>
<summary><b>Linux</b></summary>

AppImage (no installation):

```bash
chmod +x RessLess_*.AppImage
./RessLess_*.AppImage
```

If it does not start, install FUSE: `sudo apt install libfuse2`.

Debian or Ubuntu package:

```bash
sudo apt install ./RessLess_*.deb
```

To update, download the new file from the releases page.
</details>

**Check your download.** Each release includes `SHA256SUMS.txt`. Compare your file's hash with it:

```powershell
Get-FileHash .\RessLess_*      # Windows
```

```bash
shasum -a 256 RessLess_*       # macOS and Linux
```

## How it works

| 1. Add | 2. Choose | 3. Confirm | 4. Read |
|---|---|---|---|
| The account you want to check, and yours if you like. | Level 1: direct contacts. Level 2: their contacts too. | See the maximum cost, then start. Stop at any time. | The map, the links and the lists. Save a report. |

## What you get

- **Case profiles**: group the Instagram and TikTok accounts of one person.
- **Profile preview**: name, picture, bio and counts, when the platform shows them.
- **Change monitor**: checks a profile again while its page is open.
- **Connections** *(experimental)*: finds links between an account and yours. Exports JSON, HTML or PDF.
- **Careful by default**: free lookups are spaced and capped per day, and paid ones ask first.
- **Arabic and English**, right-to-left and left-to-right.

Relationship searches need your own API key from Apify, HikerAPI or LamaTok. The provider bills you directly.

## Privacy

- There is no RessLess server. The app connects from your computer to Instagram, TikTok, GitHub and the providers you set up.
- API keys are kept in your system's secure store (Windows Credential Manager, macOS Keychain, Linux Secret Service).
- Your data stays in one local folder. The Windows uninstaller asks whether to delete it.

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\com.ressless.desktop` |
| macOS | `~/Library/Application Support/com.ressless.desktop` |
| Linux | `~/.local/share/com.ressless.desktop` |

## Limits

- Results can be incomplete: large follower lists are cut. Check real charges in your provider dashboard.
- Public lookups use unofficial access. They can stop working at any time and may break a platform's terms. Look up public accounts only, and follow your local law.

## Build from source

Needs Node.js 24+, pnpm 12, Rust and the [Tauri system packages](https://tauri.app/start/prerequisites/).

```bash
pnpm install
pnpm tauri:dev     # run the app
pnpm check         # all checks and tests
pnpm tauri:build   # build the installer
```

## العربية

<div dir="rtl">

**تتابع حساب وتبي تعرف وش يربطك فيه؟**

RessLess يرسم لك الروابط بين حسابات إنستقرام وتيك توك **العامة**، وملفاتك تبقى على جهازك.

**كيف تستخدمه**

1. أضف الحساب المطلوب، وحسابك لو تبي.
2. اختر مدى البحث: المستوى 1 للمقربين مباشرة، والمستوى 2 يضيف أصحابهم.
3. شوف أعلى تكلفة ووافق، وتقدر توقف البحث بأي وقت.
4. شوف الخريطة والروابط والقوائم، واحفظ التقرير.

**التثبيت** (من [آخر إصدار](https://github.com/Zauuuid/ressless-releases/releases/latest))

| النظام | الملف | الطريقة |
|---|---|---|
| ويندوز | `setup.exe` | شغّله. لو طلع تحذير اختر More info ثم Run anyway. |
| ماك (تجريبي) | `.dmg` | اسحب التطبيق إلى Applications، وبعد أول محاولة فتح اختر Open Anyway من إعدادات الخصوصية والأمان. |
| لينكس (تجريبي) | `.AppImage` أو `.deb` | اجعل ملف AppImage قابلاً للتشغيل ثم افتحه، أو ثبّت حزمة deb. |

البحث عن العلاقات يحتاج مفتاحك الخاص من مزود البيانات، والنتائج ممكن تكون ناقصة. الوصول للمنصات غير رسمي وممكن يخالف شروطها. للحسابات العامة فقط.

</div>

## License

Copyright © 2026 RessLess. All rights reserved. No copying, modification or redistribution without written permission.
