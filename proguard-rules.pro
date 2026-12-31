# EbutYou R8 shrink rules — single-DEX target for Android 2.3.3 (API 10) -> Android 16 (API 36)

-dontobfuscate
-optimizationpasses 2
-dontusemixedcaseclassnames
-dontskipnonpubliclibraryclasses
-verbose

-dontwarn javax.naming.**
-dontwarn java.lang.invoke.**
-dontwarn java.beans.**
-dontwarn javax.annotation.**
-dontwarn org.bouncycastle.**
-dontwarn sun.security.**

# Keep Android entrypoints
-keep public class com.caygao.ebutyou.EbutYouApp { public <init>(); }
-keep public class * extends android.app.Activity { public <init>(); }
-keep public class * extends android.app.Service { public <init>(); }
-keep public class * extends android.view.View {
    public <init>(android.content.Context);
    public <init>(android.content.Context, android.util.AttributeSet);
    public <init>(android.content.Context, android.util.AttributeSet, int);
}

# Keep our own classes readable for stacktraces
-keep class com.caygao.ebutyou.** { *; }

# Keep BouncyCastle TLS classes actually referenced by our BcTlsHttpClient
-keep class org.bouncycastle.tls.TlsClientProtocol { *; }
-keep class org.bouncycastle.tls.DefaultTlsClient { *; }
-keep class org.bouncycastle.tls.crypto.impl.bc.BcTlsCrypto { *; }
-keep class org.bouncycastle.tls.ServerName { *; }
-keep class org.bouncycastle.tls.NameType { *; }
-keep class org.bouncycastle.tls.ProtocolVersion { *; }
-keep class org.bouncycastle.tls.TlsAuthentication { *; }
-keep class org.bouncycastle.tls.TlsCredentials { *; }
-keep class org.bouncycastle.tls.TlsServerCertificate { *; }

# Keep core symmetric/asymmetric/hash engines needed for TLS 1.2 handshakes
-keep class org.bouncycastle.crypto.engines.AESEngine { *; }
-keep class org.bouncycastle.crypto.engines.AESFastEngine { *; }
-keep class org.bouncycastle.crypto.engines.ChaCha7539Engine { *; }
-keep class org.bouncycastle.crypto.engines.RSAEngine { *; }
-keep class org.bouncycastle.crypto.modes.GCMBlockCipher { *; }
-keep class org.bouncycastle.crypto.modes.CBCBlockCipher { *; }
-keep class org.bouncycastle.crypto.modes.ChaCha20Poly1305 { *; }
-keep class org.bouncycastle.crypto.digests.SHA1Digest { *; }
-keep class org.bouncycastle.crypto.digests.SHA256Digest { *; }
-keep class org.bouncycastle.crypto.digests.SHA384Digest { *; }
-keep class org.bouncycastle.crypto.digests.SHA512Digest { *; }
-keep class org.bouncycastle.crypto.signers.RSADigestSigner { *; }
-keep class org.bouncycastle.crypto.signers.ECDSASigner { *; }
-keep class org.bouncycastle.crypto.signers.PSSSigner { *; }
-keep class org.bouncycastle.crypto.signers.Ed25519Signer { *; }
-keep class org.bouncycastle.crypto.agreement.ECDHBasicAgreement { *; }
-keep class org.bouncycastle.crypto.agreement.DHBasicAgreement { *; }
-keep class org.bouncycastle.crypto.agreement.X25519Agreement { *; }
-keep class org.bouncycastle.crypto.params.** { *; }
-keep class org.bouncycastle.math.ec.** { public *; }
