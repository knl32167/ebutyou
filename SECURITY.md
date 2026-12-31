# Security Policy — EbutYou

## Supported Versions
| Version | Android | Windows PC | Supported |
| :--- | :--- | :--- | :--- |
| `2.0.x` | — | Native Desktop (`egui` + `libmpv`) | Yes |
| `1.2.x` | `minSdk 10` → `targetSdk 36` | Legacy Web-UI | Yes |

## Built-in Security Controls
- **Localhost-only IPC:** Background local stream proxy binds strictly to `127.0.0.1` on an ephemeral port.
- **6-Digit LAN Pairing:** Ephemeral listener opens only on user request, auto-expires after 5 minutes, uses constant-time PIN comparison, and locks out after 5 failed attempts (`HTTP 429`).
- **Safe Supply Chain:** Zero Node.js, zero NPM, zero PHP, zero third-party ad/analytics SDKs.
- **Memory & FFI Safety (PC):** Pure Rust with zero `.unwrap()`/`.expect()` in production code, RAII resource cleanup, and `catch_unwind` around every `extern "C"` callback into `libmpv`.

## Reporting a Vulnerability
Please open a **private security advisory** at https://github.com/knl32167/ebutyou/security/advisories (preferred) or email **myselfemail2003@gmail.com** instead of posting credentials, cookies, or exploit details in public issues. Include steps to reproduce and the app version/OS.
