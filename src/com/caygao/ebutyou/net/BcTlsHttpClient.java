package com.caygao.ebutyou.net;

import org.bouncycastle.tls.CertificateRequest;
import org.bouncycastle.tls.DefaultTlsClient;
import org.bouncycastle.tls.NameType;
import org.bouncycastle.tls.ProtocolVersion;
import org.bouncycastle.tls.ServerName;
import org.bouncycastle.tls.TlsAuthentication;
import org.bouncycastle.tls.TlsClientProtocol;
import org.bouncycastle.tls.TlsCredentials;
import org.bouncycastle.tls.TlsServerCertificate;
import org.bouncycastle.tls.crypto.TlsCrypto;
import org.bouncycastle.tls.crypto.impl.bc.BcTlsCrypto;

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.Closeable;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetSocketAddress;
import java.net.Proxy;
import java.net.ProxySelector;
import java.net.Socket;
import java.net.SocketAddress;
import java.net.URI;
import java.security.SecureRandom;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Vector;
import java.util.zip.GZIPInputStream;

/**
 * Pure-Java HTTP/1.1 client over raw Socket + BouncyCastle TlsClientProtocol (TLS 1.2 + SNI).
 * Works identically on Android 2.3.3 (API 10), Android 4.4.4 (API 19), Android 12+, and JVM.
 * Zero javax.net.ssl.SNIHostName / BouncyCastleJsseProvider dependencies.
 */
public final class BcTlsHttpClient implements HttpTransport {
    private static final int MAX_REDIRECTS = 6;
    private static final String DEFAULT_UA =
            "Mozilla/5.0 (Linux; Android 10) AppleWebKit/537.36 (KHTML, like Gecko) Mobile Safari/537.36";

    private final TlsCrypto crypto;

    public BcTlsHttpClient() {
        this.crypto = new BcTlsCrypto(new SecureRandom());
    }

    @Override
    public HttpResponseData openStream(
            String method,
            String url,
            Map<String, String> headers,
            byte[] body,
            int timeoutMs) throws IOException {
        String currentUrl = url;
        String currentMethod = (method == null || method.length() == 0) ? "GET" : method.toUpperCase(Locale.US);
        byte[] currentBody = body;

        for (int hop = 0; hop <= MAX_REDIRECTS; hop++) {
            HttpResponseData resp = executeSingle(currentMethod, currentUrl, headers, currentBody, timeoutMs);
            int code = resp.statusCode;
            if (code == 301 || code == 302 || code == 303 || code == 307 || code == 308) {
                String loc = resp.getHeader("location");
                resp.close();
                if (loc == null || loc.trim().length() == 0) {
                    throw new IOException("Redirect without Location header from " + currentUrl);
                }
                URI base = URI.create(currentUrl);
                URI resolved = base.resolve(loc.trim());
                currentUrl = resolved.toString();
                if (code == 303 || ((code == 301 || code == 302) && "POST".equals(currentMethod))) {
                    currentMethod = "GET";
                    currentBody = null;
                }
                continue;
            }
            return resp;
        }
        throw new IOException("Too many redirects for " + url);
    }

    private HttpResponseData executeSingle(
            String method,
            String urlStr,
            Map<String, String> headers,
            byte[] body,
            int timeoutMs) throws IOException {
        URI uri = URI.create(urlStr);
        String scheme = uri.getScheme() == null ? "https" : uri.getScheme().toLowerCase(Locale.US);
        boolean isHttps = "https".equals(scheme);
        String host = uri.getHost();
        if (host == null || host.length() == 0) {
            throw new IOException("Invalid host in URL: " + urlStr);
        }
        int port = uri.getPort();
        if (port <= 0) {
            port = isHttps ? 443 : 80;
        }
        String path = uri.getRawPath();
        if (path == null || path.length() == 0) path = "/";
        if (uri.getRawQuery() != null && uri.getRawQuery().length() > 0) {
            path = path + "?" + uri.getRawQuery();
        }

        final InetSocketAddress proxyAddr = resolveHttpProxy(uri, isHttps);
        final Socket socket = new Socket();
        TlsClientProtocol tlsProtocol = null;
        try {
            if (proxyAddr != null) {
                socket.connect(proxyAddr, timeoutMs);
                socket.setSoTimeout(timeoutMs);
                socket.setTcpNoDelay(true);
                if (isHttps) {
                    performHttpConnectTunnel(socket, host, port);
                }
            } else {
                socket.connect(new InetSocketAddress(host, port), timeoutMs);
                socket.setSoTimeout(timeoutMs);
                socket.setTcpNoDelay(true);
            }

            final InputStream rawIn;
            final OutputStream rawOut;
            final TlsClientProtocol protoRef;
            if (isHttps) {
                tlsProtocol = new TlsClientProtocol(socket.getInputStream(), socket.getOutputStream());
                final String sniHost = host;
                tlsProtocol.connect(new DefaultTlsClient(crypto) {
                    @Override
                    protected ProtocolVersion[] getSupportedVersions() {
                        return ProtocolVersion.TLSv12.downTo(ProtocolVersion.TLSv12);
                    }

                    @Override
                    @SuppressWarnings({"rawtypes", "unchecked"})
                    protected Vector getSNIServerNames() {
                        Vector names = new Vector();
                        try {
                            names.addElement(new ServerName(NameType.host_name, sniHost.getBytes("ASCII")));
                        } catch (Throwable ignored) {
                        }
                        return names;
                    }

                    @Override
                    public TlsAuthentication getAuthentication() throws IOException {
                        return new TlsAuthentication() {
                            @Override
                            public void notifyServerCertificate(TlsServerCertificate serverCertificate) throws IOException {
                                if (serverCertificate == null || serverCertificate.getCertificate() == null
                                        || serverCertificate.getCertificate().isEmpty()) {
                                    throw new IOException("Empty server certificate chain for " + sniHost);
                                }
                            }

                            @Override
                            public TlsCredentials getClientCredentials(CertificateRequest certificateRequest) {
                                return null;
                            }
                        };
                    }
                });
                rawIn = new BufferedInputStream(tlsProtocol.getInputStream(), 16384);
                rawOut = tlsProtocol.getOutputStream();
                protoRef = tlsProtocol;
            } else {
                rawIn = new BufferedInputStream(socket.getInputStream(), 16384);
                rawOut = socket.getOutputStream();
                protoRef = null;
            }

            // Build HTTP/1.1 request
            StringBuilder req = new StringBuilder(256);
            String hostHeader = ((isHttps && port == 443) || (!isHttps && port == 80)) ? host : (host + ":" + port);
            String reqTarget = (proxyAddr != null && !isHttps) ? ("http://" + hostHeader + path) : path;
            req.append(method).append(' ').append(reqTarget).append(" HTTP/1.1\r\n");
            req.append("Host: ").append(hostHeader).append("\r\n");
            if (proxyAddr != null && !isHttps) {
                req.append("Proxy-Connection: close\r\n");
            }
            req.append("Connection: close\r\n");

            boolean hasUa = false;
            boolean hasAcceptEnc = false;
            boolean hasRange = false;
            boolean hasContentLen = false;
            if (headers != null) {
                for (Map.Entry<String, String> e : headers.entrySet()) {
                    if (e.getKey() == null || e.getValue() == null) continue;
                    String k = e.getKey().trim();
                    String kl = k.toLowerCase(Locale.US);
                    if ("host".equals(kl) || "connection".equals(kl)) continue;
                    if ("user-agent".equals(kl)) hasUa = true;
                    if ("accept-encoding".equals(kl)) hasAcceptEnc = true;
                    if ("range".equals(kl)) hasRange = true;
                    if ("content-length".equals(kl)) hasContentLen = true;
                    req.append(k).append(": ").append(e.getValue().trim()).append("\r\n");
                }
            }
            if (!hasUa) {
                req.append("User-Agent: ").append(DEFAULT_UA).append("\r\n");
            }
            if (!hasAcceptEnc && !hasRange) {
                req.append("Accept-Encoding: gzip\r\n");
            }
            if (body != null && body.length > 0 && !hasContentLen) {
                req.append("Content-Length: ").append(body.length).append("\r\n");
            } else if ("POST".equals(method) && (body == null || body.length == 0) && !hasContentLen) {
                req.append("Content-Length: 0\r\n");
            }
            req.append("\r\n");

            rawOut.write(req.toString().getBytes("ISO-8859-1"));
            if (body != null && body.length > 0) {
                rawOut.write(body);
            }
            rawOut.flush();

            // Read status line
            String statusLine = readAsciiLine(rawIn);
            if (statusLine == null || statusLine.length() == 0) {
                throw new EOFException("Empty HTTP response from " + host);
            }
            int statusCode = 0;
            String statusMsg = "";
            int sp1 = statusLine.indexOf(' ');
            if (sp1 > 0) {
                int sp2 = statusLine.indexOf(' ', sp1 + 1);
                String codeStr = sp2 > sp1 ? statusLine.substring(sp1 + 1, sp2) : statusLine.substring(sp1 + 1);
                try {
                    statusCode = Integer.parseInt(codeStr.trim());
                } catch (NumberFormatException ignored) {
                }
                if (sp2 > sp1) {
                    statusMsg = statusLine.substring(sp2 + 1).trim();
                }
            }

            // Read headers
            Map<String, String> respHeaders = new HashMap<String, String>();
            String line;
            while ((line = readAsciiLine(rawIn)) != null && line.length() > 0) {
                int colon = line.indexOf(':');
                if (colon > 0) {
                    String hk = line.substring(0, colon).trim().toLowerCase(Locale.US);
                    String hv = line.substring(colon + 1).trim();
                    respHeaders.put(hk, hv);
                }
            }

            InputStream bodyStream = null;
            if (!"HEAD".equals(method) && statusCode != 204 && statusCode != 304) {
                String te = respHeaders.get("transfer-encoding");
                String cl = respHeaders.get("content-length");
                if (te != null && te.toLowerCase(Locale.US).contains("chunked")) {
                    bodyStream = new ChunkedInputStream(rawIn);
                } else if (cl != null) {
                    try {
                        long len = Long.parseLong(cl.trim());
                        bodyStream = new FixedLengthInputStream(rawIn, len);
                    } catch (NumberFormatException e) {
                        bodyStream = rawIn;
                    }
                } else {
                    bodyStream = rawIn;
                }
                String ce = respHeaders.get("content-encoding");
                if (ce != null && ce.toLowerCase(Locale.US).contains("gzip")) {
                    bodyStream = new GZIPInputStream(bodyStream);
                    respHeaders.remove("content-length");
                    respHeaders.remove("content-encoding");
                }
            }

            Closeable closer = new Closeable() {
                @Override
                public void close() {
                    if (protoRef != null) {
                        try {
                            protoRef.close();
                        } catch (Throwable ignored) {
                        }
                    }
                    try {
                        socket.close();
                    } catch (Throwable ignored) {
                    }
                }
            };
            return new HttpResponseData(statusCode, statusMsg, respHeaders, bodyStream, urlStr, closer);
        } catch (IOException ioe) {
            closeQuietly(tlsProtocol, socket);
            throw ioe;
        } catch (Throwable t) {
            closeQuietly(tlsProtocol, socket);
            throw new IOException("TLS/HTTP error for " + host + ": " + t.getMessage(), t);
        }
    }

    private static boolean isLoopbackHost(String host) {
        if (host == null) return false;
        String h = host.trim().toLowerCase(Locale.US);
        if (h.startsWith("[") && h.endsWith("]")) {
            h = h.substring(1, h.length() - 1);
        }
        return "localhost".equals(h) || "127.0.0.1".equals(h) || "::1".equals(h) || "0.0.0.0".equals(h);
    }

    private static boolean matchesNonProxyHosts(String host, String nonProxySpec) {
        if (host == null || nonProxySpec == null || nonProxySpec.trim().length() == 0) {
            return false;
        }
        String h = host.trim().toLowerCase(Locale.US);
        String[] parts = nonProxySpec.split("\\|");
        for (int i = 0; i < parts.length; i++) {
            String pat = parts[i].trim().toLowerCase(Locale.US);
            if (pat.length() == 0) continue;
            if (pat.equals(h)) return true;
            if (pat.startsWith("*") && pat.endsWith("*") && pat.length() > 2) {
                String mid = pat.substring(1, pat.length() - 1);
                if (h.contains(mid)) return true;
            } else if (pat.startsWith("*")) {
                if (h.endsWith(pat.substring(1))) return true;
            } else if (pat.endsWith("*")) {
                if (h.startsWith(pat.substring(0, pat.length() - 1))) return true;
            }
        }
        return false;
    }

    /**
     * Resolves an HTTP proxy from JVM/Android Wi-Fi system properties (`https.proxyHost`,
     * `http.proxyHost`) or the default `ProxySelector`, bypassing loopback and `nonProxyHosts`.
     */
    public static InetSocketAddress resolveHttpProxy(URI uri, boolean isHttps) {
        if (uri == null) return null;
        String host = uri.getHost();
        if (host == null || host.length() == 0 || isLoopbackHost(host)) {
            return null;
        }
        String nonProxy = System.getProperty(isHttps ? "https.nonProxyHosts" : "http.nonProxyHosts");
        if (matchesNonProxyHosts(host, nonProxy)) {
            return null;
        }
        if (isHttps && matchesNonProxyHosts(host, System.getProperty("http.nonProxyHosts"))) {
            return null;
        }

        String pHost = null;
        String pPort = null;
        if (isHttps) {
            pHost = System.getProperty("https.proxyHost");
            pPort = System.getProperty("https.proxyPort");
        }
        if (pHost == null || pHost.trim().length() == 0) {
            pHost = System.getProperty("http.proxyHost");
            pPort = System.getProperty("http.proxyPort");
        }
        if (pHost != null && pHost.trim().length() > 0) {
            int port = 80;
            if (pPort != null && pPort.trim().length() > 0) {
                try {
                    port = Integer.parseInt(pPort.trim());
                } catch (NumberFormatException ignored) {
                    port = 80;
                }
            }
            if (port > 0 && port <= 65535) {
                return new InetSocketAddress(pHost.trim(), port);
            }
        }

        try {
            ProxySelector ps = ProxySelector.getDefault();
            if (ps != null) {
                List<Proxy> proxies = ps.select(uri);
                if (proxies != null) {
                    for (int i = 0; i < proxies.size(); i++) {
                        Proxy pr = proxies.get(i);
                        if (pr != null && pr.type() == Proxy.Type.HTTP) {
                            SocketAddress addr = pr.address();
                            if (addr instanceof InetSocketAddress) {
                                return (InetSocketAddress) addr;
                            }
                        }
                    }
                }
            }
        } catch (Throwable ignored) {
        }
        return null;
    }

    private static void performHttpConnectTunnel(Socket socket, String host, int port) throws IOException {
        OutputStream out = socket.getOutputStream();
        String target = host + ":" + port;
        String connectReq = "CONNECT " + target + " HTTP/1.1\r\n"
                + "Host: " + target + "\r\n"
                + "Proxy-Connection: Keep-Alive\r\n\r\n";
        out.write(connectReq.getBytes("ISO-8859-1"));
        out.flush();

        InputStream in = socket.getInputStream();
        String statusLine = readAsciiLine(in);
        if (statusLine == null || statusLine.length() == 0) {
            throw new EOFException("Empty response from HTTP proxy on CONNECT " + target);
        }
        int code = parseHttpStatusCode(statusLine);
        String line;
        while ((line = readAsciiLine(in)) != null && line.length() > 0) {
            // drain proxy response headers
        }
        if (code != 200) {
            throw new IOException("HTTP proxy CONNECT failed for " + target + ": " + statusLine);
        }
    }

    private static int parseHttpStatusCode(String statusLine) {
        int sp1 = statusLine.indexOf(' ');
        if (sp1 <= 0) return 0;
        int sp2 = statusLine.indexOf(' ', sp1 + 1);
        String codeStr = sp2 > sp1 ? statusLine.substring(sp1 + 1, sp2) : statusLine.substring(sp1 + 1);
        try {
            return Integer.parseInt(codeStr.trim());
        } catch (NumberFormatException ignored) {
            return 0;
        }
    }

    private static void closeQuietly(TlsClientProtocol proto, Socket sock) {
        if (proto != null) {
            try {
                proto.close();
            } catch (Throwable ignored) {
            }
        }
        try {
            sock.close();
        } catch (Throwable ignored) {
        }
    }

    private static String readAsciiLine(InputStream in) throws IOException {
        ByteArrayOutputStream baos = new ByteArrayOutputStream(128);
        int prev = -1;
        int cur;
        while ((cur = in.read()) != -1) {
            if (cur == '\n') {
                byte[] bytes = baos.toByteArray();
                int len = bytes.length;
                if (len > 0 && bytes[len - 1] == '\r') {
                    len--;
                }
                return new String(bytes, 0, len, "ISO-8859-1");
            }
            if (prev == '\r' && cur != '\n') {
                baos.write(prev);
            }
            if (cur != '\r') {
                baos.write(cur);
            }
            prev = cur;
            if (baos.size() > 65536) {
                throw new IOException("HTTP header line too long");
            }
        }
        if (baos.size() == 0) return null;
        return new String(baos.toByteArray(), "ISO-8859-1");
    }

    private static final class FixedLengthInputStream extends InputStream {
        private final InputStream in;
        private long remaining;

        FixedLengthInputStream(InputStream in, long length) {
            this.in = in;
            this.remaining = Math.max(0L, length);
        }

        @Override
        public int read() throws IOException {
            if (remaining <= 0) return -1;
            int b = in.read();
            if (b != -1) remaining--;
            return b;
        }

        @Override
        public int read(byte[] b, int off, int len) throws IOException {
            if (remaining <= 0) return -1;
            int toRead = (int) Math.min(len, remaining);
            int n = in.read(b, off, toRead);
            if (n > 0) remaining -= n;
            return n;
        }

        @Override
        public void close() throws IOException {
            in.close();
        }
    }

    private static final class ChunkedInputStream extends InputStream {
        private final InputStream in;
        private int chunkRemaining = 0;
        private boolean eof = false;
        private boolean firstChunk = true;

        ChunkedInputStream(InputStream in) {
            this.in = in;
        }

        private void readNextChunkHeader() throws IOException {
            if (!firstChunk) {
                // consume trailing CRLF of previous chunk
                readAsciiLine(in);
            }
            firstChunk = false;
            String line = readAsciiLine(in);
            if (line == null) {
                eof = true;
                return;
            }
            int semi = line.indexOf(';');
            String sizeStr = (semi >= 0 ? line.substring(0, semi) : line).trim();
            if (sizeStr.length() == 0) {
                eof = true;
                return;
            }
            int size;
            try {
                size = Integer.parseInt(sizeStr, 16);
            } catch (NumberFormatException e) {
                throw new IOException("Invalid chunk size: " + sizeStr);
            }
            if (size == 0) {
                // consume optional trailer lines
                String trailer;
                while ((trailer = readAsciiLine(in)) != null && trailer.length() > 0) {
                    // skip
                }
                eof = true;
            } else {
                chunkRemaining = size;
            }
        }

        @Override
        public int read() throws IOException {
            if (eof) return -1;
            if (chunkRemaining == 0) {
                readNextChunkHeader();
                if (eof) return -1;
            }
            int b = in.read();
            if (b == -1) {
                eof = true;
                return -1;
            }
            chunkRemaining--;
            return b;
        }

        @Override
        public int read(byte[] b, int off, int len) throws IOException {
            if (eof) return -1;
            if (chunkRemaining == 0) {
                readNextChunkHeader();
                if (eof) return -1;
            }
            int toRead = Math.min(len, chunkRemaining);
            int n = in.read(b, off, toRead);
            if (n == -1) {
                eof = true;
                return -1;
            }
            chunkRemaining -= n;
            return n;
        }

        @Override
        public void close() throws IOException {
            in.close();
        }
    }
}
