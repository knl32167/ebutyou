# Contributing to EbutYou

Thank you for helping improve **EbutYou** (Android `minSdk 10` → `targetSdk 36` & Windows Native PC).

## Architecture Rules
- **Android (`src/`):** Pure Java 7 (no lambdas, no `try-with-resources`, no AndroidX bloat, zero `.so` libs, single `classes.dex`).
- **PC (`pc-app/src/`):** Pure Rust + `eframe`/`egui` + `libmpv` (zero Edge/WebView, zero Node/Python/FFmpeg, zero `.unwrap()`/`.expect()` in non-test code).
- **UI Standards:** Bilingual Vietnamese / English (`VI / EN`), dark/light theme tokens, clean Loading / Empty / Error + Retry states.

## Build & Test Commands
```powershell
# Android JVM tests + APK + Google Play AAB
.\scripts\run_tests.ps1
.\scripts\build_apk.ps1
.\scripts\build_aab.ps1

# Windows Native PC tests + portable ZIP
.\pc-app\scripts\fetch_libmpv.ps1
.\pc-app\scripts\build_pc.ps1
```

## Pull Request Checklist
1. All unit tests pass (`run_tests.ps1` and/or `cargo test`).
2. Zero compiler warnings in changed files.
3. Update `changelog.md` with concise summary of user-visible changes.
