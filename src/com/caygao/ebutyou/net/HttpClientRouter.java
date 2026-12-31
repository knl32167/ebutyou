package com.caygao.ebutyou.net;

import android.os.Build;

import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.zip.GZIPInputStream;

/**
 * Routes HTTPS requests through pure-Java BcTlsHttpClient on Android 2.3-4.4 (API < 21)
 * or whenever Force Legacy TLS 1.2 is enabled; uses platform HttpURLConnection on API 21+.
 */
public final class HttpClientRouter implements HttpTransport {
    private static volatile boolean sForceLegacyTls = false;
    private static final HttpClientRouter INSTANCE = new HttpClientRouter();

    private final BcTlsHttpClient bcClient = new BcTlsHttpClient();

    private HttpClientRouter() {}

    public static HttpClientRouter get() {
        return INSTANCE;
    }

    public static void setForceLegacyTls(boolean force) {
        sForceLegacyTls = force;
    }

    public static boolean isUsingLegacyTls() {
        return sForceLegacyTls || Build.VERSION.SDK_INT < 21;
    }

    @Override
    public HttpResponseData openStream(
            String method,
            String url,
            Map<String, String> headers,
            byte[] body,
            int timeoutMs) throws IOException {
        if (isUsingLegacyTls()) {
            return bcClient.openStream(method, url, headers, body, timeoutMs);
        }
        return openSystemHttp(method, url, headers, body, timeoutMs);
    }

    private HttpResponseData openSystemHttp(
            String method,
            String urlStr,
            Map<String, String> headers,
            byte[] body,
            int timeoutMs) throws IOException {
        String currentUrl = urlStr;
        String currentMethod = (method == null || method.length() == 0) ? "GET" : method.toUpperCase(Locale.US);
        byte[] currentBody = body;

        for (int hop = 0; hop <= 6; hop++) {
            final HttpURLConnection conn = (HttpURLConnection) new URL(currentUrl).openConnection();
            conn.setInstanceFollowRedirects(false);
            conn.setConnectTimeout(timeoutMs);
            conn.setReadTimeout(timeoutMs);
            conn.setRequestMethod(currentMethod);
            conn.setUseCaches(false);

            boolean hasRange = false;
            boolean hasAcceptEnc = false;
            if (headers != null) {
                for (Map.Entry<String, String> e : headers.entrySet()) {
                    if (e.getKey() == null || e.getValue() == null) continue;
                    String kl = e.getKey().toLowerCase(Locale.US);
                    if ("range".equals(kl)) hasRange = true;
                    if ("accept-encoding".equals(kl)) hasAcceptEnc = true;
                    conn.setRequestProperty(e.getKey(), e.getValue());
                }
            }
            if (!hasAcceptEnc && !hasRange) {
                conn.setRequestProperty("Accept-Encoding", "gzip");
            }
            if (currentBody != null && currentBody.length > 0) {
                conn.setDoOutput(true);
                conn.setFixedLengthStreamingMode(currentBody.length);
                OutputStream os = conn.getOutputStream();
                try {
                    os.write(currentBody);
                    os.flush();
                } finally {
                    HttpResponseData.safeClose(os);
                }
            }

            int code = conn.getResponseCode();
            if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                String loc = conn.getHeaderField("Location");
                conn.disconnect();
                if (loc == null || loc.trim().length() == 0) {
                    throw new IOException("Redirect without Location header");
                }
                currentUrl = new URL(new URL(currentUrl), loc.trim()).toString();
                if (code == 303 || ((code == 301 || code == 302) && "POST".equals(currentMethod))) {
                    currentMethod = "GET";
                    currentBody = null;
                }
                continue;
            }

            Map<String, String> respHeaders = new HashMap<String, String>();
            for (Map.Entry<String, List<String>> e : conn.getHeaderFields().entrySet()) {
                if (e.getKey() != null && e.getValue() != null && !e.getValue().isEmpty()) {
                    respHeaders.put(e.getKey().toLowerCase(Locale.US), e.getValue().get(0));
                }
            }

            InputStream in = null;
            if (!"HEAD".equals(currentMethod)) {
                in = (code >= 400) ? conn.getErrorStream() : conn.getInputStream();
                String ce = respHeaders.get("content-encoding");
                if (in != null && ce != null && ce.toLowerCase(Locale.US).contains("gzip")) {
                    in = new GZIPInputStream(in);
                    respHeaders.remove("content-length");
                    respHeaders.remove("content-encoding");
                }
            }

            Closeable closer = new Closeable() {
                @Override
                public void close() {
                    try {
                        conn.disconnect();
                    } catch (Throwable ignored) {
                    }
                }
            };
            return new HttpResponseData(code, conn.getResponseMessage(), respHeaders, in, currentUrl, closer);
        }
        throw new IOException("Too many redirects for " + urlStr);
    }
}
