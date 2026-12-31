package com.caygao.ebutyou.net;

import java.io.ByteArrayOutputStream;
import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;

/**
 * Streaming HTTP response wrapper with safe resource cleanup (API 10+ pure Java 7).
 */
public final class HttpResponseData implements Closeable {
    public final int statusCode;
    public final String statusMessage;
    public final Map<String, String> headers;
    public final InputStream bodyStream;
    public final String finalUrl;
    private final Closeable connectionResource;

    public HttpResponseData(
            int statusCode,
            String statusMessage,
            Map<String, String> headers,
            InputStream bodyStream,
            String finalUrl,
            Closeable connectionResource) {
        this.statusCode = statusCode;
        this.statusMessage = statusMessage == null ? "" : statusMessage;
        Map<String, String> norm = new HashMap<String, String>();
        if (headers != null) {
            for (Map.Entry<String, String> e : headers.entrySet()) {
                if (e.getKey() != null) {
                    norm.put(e.getKey().toLowerCase(Locale.US), e.getValue());
                }
            }
        }
        this.headers = norm;
        this.bodyStream = bodyStream;
        this.finalUrl = finalUrl == null ? "" : finalUrl;
        this.connectionResource = connectionResource;
    }

    public String getHeader(String name) {
        if (name == null) return null;
        return headers.get(name.toLowerCase(Locale.US));
    }

    public long getContentLength() {
        String v = getHeader("content-length");
        if (v == null) return -1L;
        try {
            return Long.parseLong(v.trim());
        } catch (NumberFormatException e) {
            return -1L;
        }
    }

    public byte[] readAllBytes(int maxBytes) throws IOException {
        if (bodyStream == null) return new byte[0];
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int total = 0;
        try {
            int n;
            while ((n = bodyStream.read(buf)) != -1) {
                total += n;
                if (maxBytes > 0 && total > maxBytes) {
                    throw new IOException("Response exceeded limit: " + maxBytes);
                }
                out.write(buf, 0, n);
            }
            return out.toByteArray();
        } finally {
            close();
        }
    }

    public String readAllUtf8(int maxBytes) throws IOException {
        return new String(readAllBytes(maxBytes), "UTF-8");
    }

    @Override
    public void close() {
        safeClose(bodyStream);
        safeClose(connectionResource);
    }

    public static void safeClose(Closeable c) {
        if (c == null) return;
        try {
            c.close();
        } catch (Throwable ignored) {
        }
    }
}
