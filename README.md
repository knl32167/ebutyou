# EbutYou (`com.caygao.ebutyou`)

Standalone legacy-friendly video & audio streaming client for **Android 2.3.3 (API 10)** through **Android 16 (API 36)**, written in pure Java 7 + Android Framework (zero AndroidX, zero native `.so`, single-DEX R8-shrunk APK).

## Download (Prebuilt Binaries)
Get the latest ready-to-use builds from **[Releases (Latest)](https://github.com/knl32167/ebutyou/releases/latest)**:
- **Windows PC (Recommended — unzip & run):** `EbutYouPC-v2.0.0-win64-portable.zip` (bundles `EbutYouPC.exe` + `libmpv-2.dll` + usage guide; zero Edge/WebView/FFmpeg/Python required).
- **Windows PC (Quick update):** `EbutYouPC.exe` (replace the EXE next to your existing `libmpv-2.dll`).
- **Android 2.3.3 → 16:** `EbutYou.apk` (direct install) & `EbutYou.aab` (Google Play).
- **Integrity check:** `SHA256SUMS.txt`

## Highlights
- **Pure-Java TLS 1.2 (`bctls`)**: Runs directly over `java.net.Socket` via `TlsClientProtocol` on Android 2.3–4.4 (or toggled on modern Android for testing), bypassing broken OpenSSL/Stagefright stacks.
- **Local HTTP Range Proxy (`127.0.0.1`)**: Streams HTTPS progressive MP4 / M4A / HLS `.m3u8` safely into Android's `MediaPlayer` with byte-range seeking.
- **WebView-Free Account Sign-In**: Supports **Cookie / `SAPISIDHASH`** (paste header or import `cookies.txt`) and **OAuth TV Device Code (`google.com/device`, BYO Client ID)**.
- **Multi-Tier Resolver**: InnerTube (`WEB` / `ANDROID_VR` / `IOS`) with automatic `Piped` / `Invidious` mirror fallback.
- **Modern Dark/Light UI**: 16:9 feed cards, tablet multi-column grid, custom red-bar video overlay with double-tap ±10s seek, mini-player, and background audio service.

## Build & Test

### Android (`dist\EbutYou.apk`, 521.12 KB & Google Play `dist\EbutYou.aab`, 514.7 KB — v1.2.1, `versionCode=9`)
- Pure Java 7 + Android Framework (`minSdk 10` → `targetSdk 36`, single-DEX, `19/19` JVM tests PASS).
- Pure-Java HTTP/HTTPS proxy tunnel in `BcTlsHttpClient` (seamless Wi-Fi hotspot support on non-root legacy Android).
```powershell
.\scripts\fetch_libs.ps1
.\scripts\run_tests.ps1
.\scripts\build_apk.ps1
.\scripts\build_aab.ps1
```

### Windows PC Native Desktop (`dist\EbutYouPC.exe` + `libmpv-2.dll` / `EbutYouPC-v2.0.0-win64-portable.zip`, 50.95 MB — v2.0.5)
Pure Rust native desktop app (`eframe`/`egui 0.29` + `glow` OpenGL + official **`libmpv-2.dll`** + bundled `SQLite` + pure-Rust `faststart` MP4 muxer + concurrent batch `DownloadManager` + offline library + wholesome/habit-personalized Home feed + infinite scroll + 2-tier UDP/TCP LAN pairing + real account profile + bilingual `VI / EN` toggle + vector icons & YouTube-style seekbar/volume + smooth VSync scroll + international font fallback + single-process Win32 tray; `28/28` `cargo test` PASS) — **zero Edge/WebView, zero `ffmpeg`, zero Python, zero Node.js, zero MinGW DLLs**.
```powershell
.\pc-app\scripts\fetch_libmpv.ps1
.\pc-app\scripts\build_pc.ps1
```

### Links, Contact & Compliance Docs
- **Repository:** https://github.com/knl32167/ebutyou
- **Privacy Policy (Google Play URL):** https://github.com/knl32167/ebutyou/blob/main/PRIVACY_POLICY.md
- **Contact / Support:** myselfemail2003@gmail.com
- [PRIVACY_POLICY.md](PRIVACY_POLICY.md) • [SECURITY.md](SECURITY.md) • [CONTRIBUTING.md](CONTRIBUTING.md)
- Play Store listing pack: `store/play-store/` • GitHub Actions release workflow: `.github/workflows/release.yml`
- SHA-256 verification: `dist/SHA256SUMS.txt`
