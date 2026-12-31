# Google Play Data Safety Form — EbutYou (`com.caygao.ebutyou`)

| Question | Answer | Notes |
| :--- | :--- | :--- |
| Does your app collect or share any of the required user data types? | **No** | Zero analytics, zero crash reporting SDKs, zero ad SDKs. |
| Is all data encrypted in transit? | **Yes** | All remote API/media traffic uses TLS 1.2+ (system TLS or pure-Java BouncyCastle `bctls`). |
| Do you provide a way for users to request that their data is deleted? | **Yes** | All history, saved items, search history, downloads, and optional session cookies live strictly on-device and can be cleared directly inside Settings / Profile or by uninstalling the app. |
| Third-party SDKs / trackers | **None** | Only BouncyCastle TLS (`bctls` / `bcprov`) is bundled for legacy Android HTTPS support. |

- **Contact Email:** myselfemail2003@gmail.com
- **Privacy Policy URL:** https://github.com/knl32167/ebutyou/blob/main/PRIVACY_POLICY.md
- **Website / Source:** https://github.com/knl32167/ebutyou
