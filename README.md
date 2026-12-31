# EbutYou (`com.caygao.ebutyou`)

Lightweight, privacy-first, ad-free video & audio streaming client for **Android 2.3.3 (API 10) → Android 16 (API 36)** and **Windows Native PC (x64)**.

- **Zero tracking, zero ads, zero account requirement** — all history, subscriptions, saved videos, downloads, and settings live strictly on-device (`SQLite` / `SharedPreferences`).
- **Android:** Pure Java 7 + Android Framework (zero AndroidX, zero native `.so`, single-DEX R8-shrunk APK ~`521 KB`).
- **Windows PC:** Pure Rust + `eframe`/`egui 0.29` + `glow` OpenGL + `libmpv-2.dll` (zero Edge/WebView, zero FFmpeg, zero Python, zero Node.js, zero MinGW DLLs).

---

## Download (Prebuilt Binaries)

Latest release: **[Releases (`v2.0.5`)](https://github.com/knl32167/ebutyou/releases/latest)**

| Platform | File | Size | Notes |
|---|---|---:|---|
| **Windows PC (Recommended)** | [EbutYouPC-v2.0.0-win64-portable.zip](https://github.com/knl32167/ebutyou/releases/download/v2.0.5/EbutYouPC-v2.0.0-win64-portable.zip) | `50.95 MB` | Unzip & run — bundles `EbutYouPC.exe` + `libmpv-2.dll` + guide |
| **Windows PC (Quick Update)** | [EbutYouPC.exe](https://github.com/knl32167/ebutyou/releases/download/v2.0.5/EbutYouPC.exe) | `11.48 MB` | Replace EXE next to your existing `libmpv-2.dll` |
| **Android (2.3.3 → 16)** | [EbutYou.apk](https://github.com/knl32167/ebutyou/releases/download/v2.0.5/EbutYou.apk) | `521.12 KB` | Direct install (`minSdk 10`, `targetSdk 36`, v1/v2/v3 signed) |
| **Google Play Bundle** | [EbutYou.aab](https://github.com/knl32167/ebutyou/releases/download/v2.0.5/EbutYou.aab) | `515.81 KB` | Signed App Bundle (`versionCode=9`, `1.2.1`) |
| **Checksums** | [SHA256SUMS.txt](https://github.com/knl32167/ebutyou/releases/download/v2.0.5/SHA256SUMS.txt) | `422 B` | SHA-256 verification for all artifacts |

---

## Features

### 1. Playback, Multi-Tier Streaming & Audio-Only Mode
- **Multi-tier stream resolver:** InnerTube (`WEB` / `ANDROID_VR` / `IOS`) with automatic sticky-winner fallback across `Piped` and `Invidious` mirrors (bypasses `LOGIN_REQUIRED` / `403` errors).
- **High-quality video & audio:** Adaptive HD pairs up to **1080p** and **Opus / M4A** audio, plus progressive MP4 and HLS `.m3u8` support with automatic fallback to untried streams on `libmpv` error.
- **Audio-Only mode (zero video bytes):** Disables video decoding (`vid=no` on PC, dedicated audio track on Android) to eliminate video buffering stutter and save battery/bandwidth.
- **Session-persistent Audio/Video toggle:** Toggling Audio ↔ Video persists across videos for the entire app session and resets to default only on full app exit (both PC & Android).
- **Native aspect ratio preservation:** `Fit / Fill` (`Gốc / Lấp đầy`) toggle on PC (`keepaspect=yes`, `panscan`) and dynamic `VideoModels.fitAspectRatio` on Android (4:3, 16:9, 9:16, 21:9, 20:9).
- **Controls & background playback:** Speed control (`0.5×`–`2.0×`), quality picker, volume boost up to `150%` on PC, double-tap `±10s` seek on Android, bottom mini-player, Android foreground `PlaybackService`, and instant single-process **Win32 system tray** (`Close-to-Tray` with `<5ms` hide, zero Edge flash).

### 2. Feed, Search, Queue & Discovery
- **Wholesome first-run & local habit-based Home feed:** First-time guests receive curated **Education, Science, Animation, and Music** videos; returning guests receive recommendations derived strictly from local watch/search/saved/subscription habits.
- **Content-safety filter:** Filters out livestreams, empty durations, and horror/violence/gambling/toxic keywords on Home & Explore (Search remains unfiltered).
- **Infinite scroll everywhere:** Automatic pagination with ID deduplication across **Home**, **Explore**, **Search**, **Up Next**, and **More videos to watch** below the player (auto-resets to top on new searches/tabs).
- **IME-safe search autocomplete & playlist URLs:** Live Vietnamese/CJK-safe suggestions (`ArrowDown`/`ArrowUp`/`Enter`/`Esc`, skips navigation while composing) anchored under the search bar, plus direct playlist URL/ID detection (`"Play All"` & `"Download Playlist"`).
- **Playing Queue:** Add to queue, Play Next, reorder/remove, clear queue, and Autoplay toggle.

### 3. Downloads & Offline Library (Zero FFmpeg / Zero `yt-dlp`)
- **Built-in lossless MP4 muxers:** Pure-Rust non-fragmented **`faststart` MP4 muxer** on PC (`ftyp`/`moov`/`mdat` — VLC seeks cleanly without fragmentation stalls) and pure-Java **interleaved `Mp4TrackMuxer`** on Android.
- **Non-blocking batch download manager:** Multi-video selection (`Batch` / `Chọn tải`), configurable **`Video` / `Audio`** format and quality per video, concurrent queue (`MAX_CONCURRENT_JOBS = 2` on PC, parallel 1 MB `Range` workers), cancel/retry, and live progress badge in topbar.
- **Custom folder & VLC-friendly playlist grouping:** Pick any storage folder and optionally auto-group playlist downloads into `<download_dir>/<PlaylistName>/01 - <Title>.mp4`.
- **Built-in Offline Library:** Filter by `All / Video / Audio` or playlist folder, play offline directly (zero proxy/network), auto-play next episode, or open externally (e.g., VLC / Explorer).

### 4. Account Sign-In & 6-Digit LAN Pairing
- **WebView-free sign-in:** Works cleanly on legacy Android 2.3–4.4 and PC without embedded browsers.
- **6-digit PIN LAN pairing (PC ↔ Phone / Phone ↔ Phone):** Ephemeral Wi-Fi HTTP server (`:18765`, 5-min TTL, constant-time PIN check, 5-attempt `429` lockout) with **2-tier auto-discovery** (multi-burst UDP subnet broadcast `:18766` + parallel `/24` TCP `/api/pair/ping` probe) and manual IP fallback.
- **Cookie & OAuth TV Device Code:** Paste `Cookie` / import Netscape `cookies.txt` (`SAPISIDHASH`), or use `google.com/device` with your own OAuth Client ID.
- **Real account profile:** Fetches & displays real account name, `@handle`, email, and circular avatar via InnerTube `account_menu`.

### 5. Legacy & Modern Android Engineering (`minSdk 10` → `targetSdk 36`)
- **Pure-Java TLS 1.2 (`bctls`):** Runs directly over `java.net.Socket` on Android 2.3–4.4 (or toggled on modern Android), bypassing outdated system OpenSSL/Stagefright stacks.
- **Pure-Java HTTP/HTTPS proxy tunnel (`BcTlsHttpClient`):** Supports `http.proxyHost`/`https.proxyHost` + `ProxySelector` + HTTPS `CONNECT` tunneling (bypassing loopback & `nonProxyHosts`) so non-root legacy devices work smoothly over Wi-Fi Direct hotspots.
- **Localhost Range/HLS proxy (`127.0.0.1`):** Serves `200`/`206 Partial Content` and rewritten `.m3u8` playlists directly to Android's `MediaPlayer`.
- **Modern Android display handling:** API 30+ `WindowInsetsController` + legacy status/nav bar contrast sync, `LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES`, centered bottom nav icons/labels, and circular `BitmapShader` channel avatars (API 10 safe).

### 6. Modern Windows Native PC UI/UX (`v2.0.5`)
- **Vector icon & pill design system (`pc-app/src/ui/icons.rs`):** 23 geometric vector icons (zero missing `□` glyphs), consistent rounded pills/chips (`Rounding::same(16.0)`, `12–14px` horizontal offset padding, `1px` borders), Dark (`#0B0F14`) & Light themes, and 1-tap **`VI / EN`** bilingual toggle.
- **YouTube-style Watch layout:** Pinned video player + control bar + clickable sticky compact title bar (`26×26` circular avatar + `↑ Top`), **2-row control bar** (Row 1: start timestamp → indented thin red seekbar with hover ghost bar, expanding thumb & timestamp pill → total duration; Row 2: transport icons + left-to-right speaker/volume bar `0–150%` with red boost zone | speed, quality, Audio/Video, Fit/Fill, fullscreen), and YouTube-style related grid below description.
- **Always-visible navigation:** Topbar circular **Back (`←`)** button (`can_go_back()` / `go_back()`), `Alt+←`, and mouse side Back button (`Extra1`).
- **Silky VSync smooth scroll & performance:** Exponential mouse-wheel easing (`0%` idle CPU), `O(1)` virtualized grids (`ScrollArea::show_viewport`), shared Tokio thumbnail loader (`Semaphore(6)`, off-thread downscale, `MAX_UPLOADS_PER_FRAME = 3`), and zero per-frame allocations in `App::update()`.
- **International Unicode font fallback:** Instant `Segoe UI` startup + background Windows system font loading covering **Vietnamese, Chinese (Simplified/Traditional), Japanese, Korean, Arabic/Persian/Hebrew, Thai/Lao, Indic, African scripts, Symbols, and Emoji**.
- **OpenGL FBO safety:** `MPV_OPENGL_FBO_FLIP_Y = 1` + strict `GL_SCISSOR_TEST` / `GL_FRAMEBUFFER_SRGB` / viewport guard preventing upside-down frames and black streaks after scrolling or switching `Audio → Video`.

---

## PC Keyboard Shortcuts

| Key | Action |
|---|---|
| `Space` / `K` | Play / Pause |
| `J` / `L` | Seek `-10s` / `+10s` |
| `←` / `→` | Seek `-5s` / `+5s` |
| `M` | Mute / Unmute |
| `F` | Toggle Fullscreen |
| `/` | Focus Search bar |
| `Alt+←` / Mouse Back (`Extra1`) | Navigate Back |
| `↓` / `↑` / `Enter` / `Esc` (Search) | Cycle & submit autocomplete suggestions (IME-safe) |
| `Esc` | Close modal / exit fullscreen / dismiss suggestions / go back |

---

## Project Structure

```text
cg_ebutyou/
├── src/com/caygao/ebutyou/   # Android pure Java 7 source (api, data, download, net, player, ui)
├── res/                      # Android resources & adaptive/legacy launcher icons
├── tests/                    # Android JVM unit & live E2E test suite (19 tests)
├── scripts/                  # fetch_libs.ps1, run_tests.ps1, build_apk.ps1, build_aab.ps1
├── pc-app/
│   ├── src/                  # Windows Native PC Rust source (mpv, muxer, proxy, db, pairing, tray, ui/)
│   ├── web/                  # Embedded fallback assets for --headless mode
│   └── scripts/              # fetch_libmpv.ps1, build_pc.ps1, gen_ico.py
├── store/play-store/         # Google Play VI/EN listings, Data Safety, release notes
├── PRIVACY_POLICY.md         # Public Privacy Policy (Play Store URL)
├── SECURITY.md               # Security controls & vulnerability reporting
├── CONTRIBUTING.md           # Architecture rules & PR checklist
└── changelog.md              # Full version history
```

---

## Build & Test

### Android (`dist\EbutYou.apk` & `dist\EbutYou.aab`)
```powershell
.\scripts\fetch_libs.ps1
.\scripts\run_tests.ps1     # 19/19 JVM tests PASS
.\scripts\build_apk.ps1     # Signed single-DEX APK (minSdk 10 -> targetSdk 36, 16 KB aligned)
.\scripts\build_aab.ps1     # Signed Google Play AAB (bundletool validated)
```

### Windows PC Native Desktop (`dist\EbutYouPC.exe` + `libmpv-2.dll` + portable `.zip`)
```powershell
.\pc-app\scripts\fetch_libmpv.ps1
.\pc-app\scripts\build_pc.ps1   # 28/28 cargo test PASS, 0 warnings, 0 MinGW DLLs
```

---

## Privacy, Security & Contact
- **Repository:** https://github.com/knl32167/ebutyou
- **Privacy Policy (Google Play URL):** https://github.com/knl32167/ebutyou/blob/main/PRIVACY_POLICY.md
- **Contact / Support:** `myselfemail2003@gmail.com`
- **Docs:** [PRIVACY_POLICY.md](PRIVACY_POLICY.md) • [SECURITY.md](SECURITY.md) • [CONTRIBUTING.md](CONTRIBUTING.md) • [changelog.md](changelog.md) • [LICENSE](LICENSE)
- Verified on **POCO F3** (Android 13), **LG V50** (Android 12), **DOCOMO F-03G** (Android 4.4.4 KitKat), and **Windows 10/11 x64**.
