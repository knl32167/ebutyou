package com.caygao.ebutyou.net;

import java.io.BufferedReader;
import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URI;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Localhost loopback HTTP Range proxy (127.0.0.1) so Android 2.3/4.4 MediaPlayer (Stagefright)
 * can play & seek modern HTTPS MP4/M4A/HLS streams without native TLS 1.2 support.
 */
public final class LocalRangeProxy implements Closeable {
    private static final int MAX_ENTRIES = 64;
    private static final int STREAM_BUF = 16384;
    private static final int UPSTREAM_TIMEOUT_MS = 20000;

    private static final class Entry {
        final String targetUrl;
        final Map<String, String> headers;
        final String contentType;
        final boolean isHlsManifest;

        Entry(String targetUrl, Map<String, String> headers, String contentType, boolean isHlsManifest) {
            this.targetUrl = targetUrl;
            this.headers = headers == null ? new HashMap<String, String>() : new HashMap<String, String>(headers);
            this.contentType = contentType;
            this.isHlsManifest = isHlsManifest;
        }
    }

    private final HttpTransport transport;
    private final Map<String, Entry> entries;
    private final AtomicInteger tokenSeq = new AtomicInteger(1);
    private volatile ServerSocket serverSocket;
    private volatile boolean running;
    private volatile int port = -1;

    public LocalRangeProxy(HttpTransport transport) {
        this.transport = transport;
        this.entries = new LinkedHashMap<String, Entry>(16, 0.75f, true) {
            @Override
            protected boolean removeEldestEntry(java.util.Map.Entry<String, LocalRangeProxy.Entry> eldest) {
                return size() > MAX_ENTRIES;
            }
        };
    }

    public synchronized void start() throws IOException {
        if (running && serverSocket != null && !serverSocket.isClosed()) {
            return;
        }
        serverSocket = new ServerSocket(0, 16, InetAddress.getByName("127.0.0.1"));
        port = serverSocket.getLocalPort();
        running = true;
        Thread acceptThread = new Thread(new Runnable() {
            @Override
            public void run() {
                acceptLoop();
            }
        }, "EbutRangeProxy-" + port);
        acceptThread.setDaemon(true);
        acceptThread.start();
    }

    public int getPort() {
        return port;
    }

    public String registerStream(String targetUrl, Map<String, String> headers, String contentType, boolean isHls)
            throws IOException {
        if (!running || port <= 0) {
            start();
        }
        String token = "t" + tokenSeq.getAndIncrement() + "_" + (System.nanoTime() & 0xFFFFL);
        String lowCt = contentType != null ? contentType.toLowerCase(Locale.US) : "";
        String ext = isHls ? ".m3u8"
                : (lowCt.contains("webm") || lowCt.contains("opus") ? ".webm"
                : (lowCt.contains("audio") ? ".m4a" : ".mp4"));
        synchronized (entries) {
            entries.put(token, new Entry(targetUrl, headers, contentType, isHls));
        }
        return "http://127.0.0.1:" + port + "/s/" + token + ext;
    }

    private String registerSubUrl(String targetUrl, Map<String, String> headers, boolean isM3u8) {
        String token = "s" + tokenSeq.getAndIncrement() + "_" + (System.nanoTime() & 0xFFFFL);
        String ext = isM3u8 ? ".m3u8" : ".ts";
        String ctype = isM3u8 ? "application/vnd.apple.mpegurl" : "video/mp2t";
        synchronized (entries) {
            entries.put(token, new Entry(targetUrl, headers, ctype, isM3u8));
        }
        return "http://127.0.0.1:" + port + "/s/" + token + ext;
    }

    private void acceptLoop() {
        while (running) {
            final Socket client;
            try {
                client = serverSocket.accept();
            } catch (IOException e) {
                if (running) {
                    continue;
                }
                break;
            }
            Thread t = new Thread(new Runnable() {
                @Override
                public void run() {
                    handleClient(client);
                }
            }, "EbutRangeWorker");
            t.setDaemon(true);
            t.start();
        }
    }

    private void handleClient(Socket client) {
        HttpResponseData upstream = null;
        OutputStream out = null;
        try {
            client.setSoTimeout(30000);
            client.setTcpNoDelay(true);
            BufferedReader reader = new BufferedReader(new InputStreamReader(client.getInputStream(), "ISO-8859-1"));
            String reqLine = reader.readLine();
            if (reqLine == null || reqLine.length() == 0) return;

            String[] parts = reqLine.split(" ");
            if (parts.length < 2) return;
            String method = parts[0].toUpperCase(Locale.US);
            String path = parts[1];

            Map<String, String> clientHeaders = new HashMap<String, String>();
            String line;
            while ((line = reader.readLine()) != null && line.length() > 0) {
                int colon = line.indexOf(':');
                if (colon > 0) {
                    clientHeaders.put(line.substring(0, colon).trim().toLowerCase(Locale.US),
                            line.substring(colon + 1).trim());
                }
            }

            out = client.getOutputStream();
            Entry entry = lookupEntry(path);
            if (entry == null) {
                writeSimpleResponse(out, 404, "Not Found", "Stream token expired");
                return;
            }

            Map<String, String> upHeaders = new HashMap<String, String>(entry.headers);
            String range = clientHeaders.get("range");
            if (range != null && range.length() > 0 && !entry.isHlsManifest) {
                upHeaders.put("Range", range);
            }
            upHeaders.put("Accept-Encoding", "identity");

            upstream = transport.openStream("HEAD".equals(method) ? "HEAD" : "GET",
                    entry.targetUrl, upHeaders, null, UPSTREAM_TIMEOUT_MS);

            if (entry.isHlsManifest && upstream.statusCode >= 200 && upstream.statusCode < 300) {
                String raw = upstream.readAllUtf8(2 * 1024 * 1024);
                String rewritten = rewriteM3u8(raw, upstream.finalUrl.length() > 0 ? upstream.finalUrl : entry.targetUrl, entry.headers);
                byte[] bytes = rewritten.getBytes("UTF-8");
                StringBuilder hdr = new StringBuilder();
                hdr.append("HTTP/1.1 200 OK\r\n");
                hdr.append("Content-Type: application/vnd.apple.mpegurl\r\n");
                hdr.append("Content-Length: ").append(bytes.length).append("\r\n");
                hdr.append("Connection: close\r\n\r\n");
                out.write(hdr.toString().getBytes("ISO-8859-1"));
                if (!"HEAD".equals(method)) {
                    out.write(bytes);
                }
                out.flush();
                return;
            }

            int status = upstream.statusCode;
            String reason = upstream.statusMessage.length() > 0 ? upstream.statusMessage : (status == 206 ? "Partial Content" : "OK");
            String ctype = entry.contentType;
            if (ctype == null || ctype.length() == 0) {
                ctype = upstream.getHeader("content-type");
            }
            if (ctype == null || ctype.length() == 0) {
                ctype = "application/octet-stream";
            }

            StringBuilder hdr = new StringBuilder(256);
            hdr.append("HTTP/1.1 ").append(status).append(' ').append(reason).append("\r\n");
            hdr.append("Content-Type: ").append(ctype).append("\r\n");
            hdr.append("Accept-Ranges: bytes\r\n");
            String contentRange = upstream.getHeader("content-range");
            if (contentRange != null) {
                hdr.append("Content-Range: ").append(contentRange).append("\r\n");
            }
            String contentLength = upstream.getHeader("content-length");
            if (contentLength != null) {
                hdr.append("Content-Length: ").append(contentLength).append("\r\n");
            }
            hdr.append("Connection: close\r\n\r\n");
            out.write(hdr.toString().getBytes("ISO-8859-1"));
            out.flush();

            if (!"HEAD".equals(method) && upstream.bodyStream != null) {
                InputStream in = upstream.bodyStream;
                byte[] buf = new byte[STREAM_BUF];
                int n;
                while ((n = in.read(buf)) != -1) {
                    out.write(buf, 0, n);
                }
                out.flush();
            }
        } catch (IOException ignored) {
            // Client disconnected (seek/stop) or upstream closed
        } catch (Throwable ignored) {
        } finally {
            HttpResponseData.safeClose(upstream);
            HttpResponseData.safeClose(out);
            try {
                client.close();
            } catch (Throwable ignored) {
            }
        }
    }

    private Entry lookupEntry(String path) {
        if (path == null || !path.startsWith("/s/")) return null;
        String rest = path.substring(3);
        int q = rest.indexOf('?');
        if (q >= 0) rest = rest.substring(0, q);
        int dot = rest.indexOf('.');
        String token = dot >= 0 ? rest.substring(0, dot) : rest;
        synchronized (entries) {
            return entries.get(token);
        }
    }

    private String rewriteM3u8(String manifest, String baseUrl, Map<String, String> headers) {
        URI base;
        try {
            base = URI.create(baseUrl);
        } catch (Throwable e) {
            return manifest;
        }
        StringBuilder out = new StringBuilder(manifest.length() + 512);
        String[] lines = manifest.split("\r?\n");
        for (int i = 0; i < lines.length; i++) {
            String ln = lines[i];
            String trimmed = ln.trim();
            if (trimmed.length() == 0) {
                out.append('\n');
                continue;
            }
            if (trimmed.startsWith("#")) {
                // Rewrite URI="..." attributes inside #EXT-X-MAP / #EXT-X-KEY / #EXT-X-MEDIA
                int uriIdx = trimmed.indexOf("URI=\"");
                if (uriIdx >= 0) {
                    int endQ = trimmed.indexOf('"', uriIdx + 5);
                    if (endQ > uriIdx + 5) {
                        String orig = trimmed.substring(uriIdx + 5, endQ);
                        String abs = base.resolve(orig).toString();
                        boolean isPl = abs.contains(".m3u8") || abs.contains("/playlist/");
                        String proxied = registerSubUrl(abs, headers, isPl);
                        ln = trimmed.substring(0, uriIdx + 5) + proxied + trimmed.substring(endQ);
                    }
                }
                out.append(ln).append('\n');
            } else {
                String abs = base.resolve(trimmed).toString();
                boolean isPl = abs.contains(".m3u8") || abs.contains("playlist");
                out.append(registerSubUrl(abs, headers, isPl)).append('\n');
            }
        }
        return out.toString();
    }

    private static void writeSimpleResponse(OutputStream out, int code, String reason, String body) throws IOException {
        byte[] bytes = body.getBytes("UTF-8");
        String hdr = "HTTP/1.1 " + code + " " + reason + "\r\nContent-Type: text/plain\r\nContent-Length: "
                + bytes.length + "\r\nConnection: close\r\n\r\n";
        out.write(hdr.getBytes("ISO-8859-1"));
        out.write(bytes);
        out.flush();
    }

    @Override
    public synchronized void close() {
        running = false;
        if (serverSocket != null) {
            try {
                serverSocket.close();
            } catch (Throwable ignored) {
            }
            serverSocket = null;
        }
        synchronized (entries) {
            entries.clear();
        }
    }
}
