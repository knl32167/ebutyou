package com.caygao.ebutyou.net;

import com.caygao.ebutyou.api.AccountAuth;

import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.Closeable;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.InterfaceAddress;
import java.net.NetworkInterface;
import java.net.ServerSocket;
import java.net.Socket;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Temporary LAN 6-digit PIN pairing server + UDP discovery + phone-to-phone sender.
 * Lets users sign into Android 2.3/4.4 devices in seconds from a PC browser OR a modern Android phone.
 * Zero android.* imports — 100% JVM unit-testable.
 */
public final class PairingLoginServer implements Closeable {
    public static final int DEFAULT_HTTP_PORT = 18765;
    public static final int DEFAULT_UDP_PORT = 18766;
    public static final String DISCOVER_MAGIC = "EBUTYOU_PAIR_DISCOVER";
    public static final String REPLY_PREFIX = "EBUTYOU_PAIR_HERE:";
    public static final int MAX_WRONG_ATTEMPTS = 5;
    public static final long SESSION_TTL_MS = 5L * 60L * 1000L;

    public interface PairingCallback {
        void onCookieReceived(String normalizedCookie);
        void onError(String message);
    }

    private final String pin;
    private final PairingCallback callback;
    private final int requestedHttpPort;
    private final int udpPort;

    private volatile ServerSocket serverSocket;
    private volatile DatagramSocket udpSocket;
    private volatile boolean running = false;
    private volatile int tcpPort = -1;
    private volatile int wrongAttempts = 0;
    private volatile long startedAtMs = 0L;

    public PairingLoginServer(PairingCallback callback) {
        this(callback, DEFAULT_HTTP_PORT, DEFAULT_UDP_PORT);
    }

    public PairingLoginServer(PairingCallback callback, int httpPort, int udpPort) {
        this.callback = callback;
        this.requestedHttpPort = httpPort;
        this.udpPort = udpPort;
        SecureRandom sr = new SecureRandom();
        int code = sr.nextInt(1000000);
        this.pin = String.format(Locale.US, "%06d", code);
    }

    public String getPin() {
        return pin;
    }

    public String getFormattedPin() {
        return pin.substring(0, 3) + " " + pin.substring(3, 6);
    }

    public int getPort() {
        return tcpPort;
    }

    public int getWrongAttempts() {
        return wrongAttempts;
    }

    public boolean isRunning() {
        return running;
    }

    public synchronized void start() throws IOException {
        if (running) return;
        try {
            serverSocket = new ServerSocket(requestedHttpPort, 8, InetAddress.getByName("0.0.0.0"));
        } catch (IOException busy) {
            serverSocket = new ServerSocket(0, 8, InetAddress.getByName("0.0.0.0"));
        }
        tcpPort = serverSocket.getLocalPort();
        running = true;
        startedAtMs = System.currentTimeMillis();

        Thread tcpThread = new Thread(new Runnable() {
            @Override public void run() { acceptLoop(); }
        }, "EbutPairHttp");
        tcpThread.setDaemon(true);
        tcpThread.start();

        if (udpPort > 0) {
            try {
                udpSocket = new DatagramSocket(udpPort);
                udpSocket.setBroadcast(true);
                Thread udpThread = new Thread(new Runnable() {
                    @Override public void run() { udpLoop(); }
                }, "EbutPairUdp");
                udpThread.setDaemon(true);
                udpThread.start();
            } catch (Throwable ignored) {
                // UDP discovery is optional; user can always open http://<ip>:<port>
            }
        }
    }

    private void acceptLoop() {
        while (running) {
            if (System.currentTimeMillis() - startedAtMs > SESSION_TTL_MS) {
                if (callback != null) callback.onError("Mã 6 số đã hết hạn (5 phút).");
                close();
                break;
            }
            final Socket client;
            try {
                client = serverSocket.accept();
            } catch (IOException e) {
                if (running) continue;
                break;
            }
            Thread worker = new Thread(new Runnable() {
                @Override public void run() { handleClient(client); }
            }, "EbutPairWorker");
            worker.setDaemon(true);
            worker.start();
        }
    }

    private void udpLoop() {
        byte[] buf = new byte[256];
        while (running && udpSocket != null && !udpSocket.isClosed()) {
            try {
                DatagramPacket pkt = new DatagramPacket(buf, buf.length);
                udpSocket.receive(pkt);
                String msg = new String(pkt.getData(), 0, pkt.getLength(), "UTF-8").trim();
                if (DISCOVER_MAGIC.equals(msg)) {
                    byte[] reply = (REPLY_PREFIX + tcpPort).getBytes("UTF-8");
                    DatagramPacket out = new DatagramPacket(reply, reply.length, pkt.getAddress(), pkt.getPort());
                    udpSocket.send(out);
                }
            } catch (Throwable ignored) {
                if (!running) break;
            }
        }
    }

    private void handleClient(Socket client) {
        OutputStream out = null;
        try {
            client.setSoTimeout(10000);
            InputStream rawIn = client.getInputStream();
            BufferedReader reader = new BufferedReader(new InputStreamReader(rawIn, "ISO-8859-1"));
            String reqLine = reader.readLine();
            if (reqLine == null || reqLine.length() == 0) return;
            String[] parts = reqLine.split(" ");
            if (parts.length < 2) return;
            String method = parts[0].toUpperCase(Locale.US);
            String path = parts[1];

            int contentLength = 0;
            String line;
            while ((line = reader.readLine()) != null && line.length() > 0) {
                int colon = line.indexOf(':');
                if (colon > 0) {
                    String k = line.substring(0, colon).trim().toLowerCase(Locale.US);
                    if ("content-length".equals(k)) {
                        try {
                            contentLength = Integer.parseInt(line.substring(colon + 1).trim());
                        } catch (NumberFormatException ignored) {
                        }
                    }
                }
            }

            out = client.getOutputStream();
            if ("GET".equals(method) && (path.equals("/") || path.startsWith("/?"))) {
                byte[] html = buildHtmlPage().getBytes("UTF-8");
                writeResponse(out, 200, "OK", "text/html; charset=utf-8", html);
                return;
            }
            if ("GET".equals(method) && path.startsWith("/api/pair/ping")) {
                writeJson(out, 200, "OK", "{\"app\":\"EbutYouPair\",\"port\":" + tcpPort + "}");
                return;
            }
            if ("POST".equals(method) && path.startsWith("/api/pair")) {
                if (contentLength <= 0 || contentLength > 512 * 1024) {
                    writeJson(out, 400, "Bad Request", "{\"ok\":false,\"error\":\"Nội dung không hợp lệ\"}");
                    return;
                }
                char[] cbuf = new char[contentLength];
                int read = 0;
                while (read < contentLength) {
                    int n = reader.read(cbuf, read, contentLength - read);
                    if (n < 0) break;
                    read += n;
                }
                String body = new String(cbuf, 0, read);
                handlePairPost(out, body);
                return;
            }
            writeJson(out, 404, "Not Found", "{\"ok\":false,\"error\":\"Not found\"}");
        } catch (Throwable ignored) {
        } finally {
            HttpResponseData.safeClose(out);
            try { client.close(); } catch (Throwable ignored) {}
        }
    }

    private void handlePairPost(OutputStream out, String body) throws IOException {
        if (wrongAttempts >= MAX_WRONG_ATTEMPTS) {
            writeJson(out, 429, "Too Many Requests", "{\"ok\":false,\"error\":\"Quá 5 lần sai mã. Đã khóa phiên.\"}");
            close();
            return;
        }
        String givenPin = "";
        String rawCookie = "";
        try {
            JSONObject j = new JSONObject(body);
            givenPin = j.optString("pin", "").replaceAll("\\s+", "");
            rawCookie = j.optString("cookie", "");
        } catch (Throwable t) {
            writeJson(out, 400, "Bad Request", "{\"ok\":false,\"error\":\"JSON lỗi\"}");
            return;
        }

        if (!constantTimeEquals(pin, givenPin)) {
            wrongAttempts++;
            if (wrongAttempts >= MAX_WRONG_ATTEMPTS) {
                writeJson(out, 429, "Too Many Requests", "{\"ok\":false,\"error\":\"Sai quá 5 lần. Phiên đã đóng.\"}");
                if (callback != null) callback.onError("Sai mã quá 5 lần. Phiên ghép đôi đã đóng.");
                close();
            } else {
                int left = MAX_WRONG_ATTEMPTS - wrongAttempts;
                writeJson(out, 403, "Forbidden", "{\"ok\":false,\"error\":\"Sai mã 6 số (còn " + left + " lần)\"}");
            }
            return;
        }

        String normalized = AccountAuth.parseCookieInput(rawCookie);
        if (!AccountAuth.hasValidCookie(normalized)) {
            writeJson(out, 400, "Bad Request", "{\"ok\":false,\"error\":\"Cookie thiếu SAPISID hoặc __Secure-3PAPISID\"}");
            return;
        }

        if (callback != null) {
            callback.onCookieReceived(normalized);
        }
        writeJson(out, 200, "OK", "{\"ok\":true,\"message\":\"Đã đăng nhập thành công!\"}");
        close();
    }

    public static String sendPairingOverLan(
            HttpTransport http,
            String pin,
            String cookie,
            String optionalTargetIp,
            int udpPort,
            int defaultTcpPort) throws IOException {
        String cleanPin = pin == null ? "" : pin.replaceAll("\\s+", "");
        if (cleanPin.length() != 6) {
            throw new IOException("Vui lòng nhập đủ 6 chữ số.");
        }
        String normalizedCookie = AccountAuth.parseCookieInput(cookie);
        if (!AccountAuth.hasValidCookie(normalizedCookie)) {
            throw new IOException("Thiết bị này chưa có Cookie đăng nhập hợp lệ.");
        }

        String host = optionalTargetIp == null ? "" : optionalTargetIp.trim();
        int port = defaultTcpPort > 0 ? defaultTcpPort : DEFAULT_HTTP_PORT;
        if (host.length() == 0) {
            String found = discoverReceiver(udpPort > 0 ? udpPort : DEFAULT_UDP_PORT, 2500);
            if (found == null) {
                throw new IOException("Không tìm thấy máy nhận qua Wi-Fi (đã thử UDP & quét cổng 18765). Hãy nhập IP hiển thị trên máy nhận.");
            }
            int colon = found.lastIndexOf(':');
            host = found.substring(0, colon);
            port = Integer.parseInt(found.substring(colon + 1));
        }

        JSONObject payload = new JSONObject();
        try {
            payload.put("pin", cleanPin);
            payload.put("cookie", normalizedCookie);
        } catch (Throwable t) {
            throw new IOException("JSON error");
        }
        Map<String, String> headers = new HashMap<String, String>();
        headers.put("Content-Type", "application/json");
        HttpResponseData resp = http.openStream("POST", "http://" + host + ":" + port + "/api/pair",
                headers, payload.toString().getBytes("UTF-8"), 8000);
        String text = resp.readAllUtf8(65536);
        try {
            JSONObject r = new JSONObject(text);
            if (resp.statusCode == 200 && r.optBoolean("ok", false)) {
                return r.optString("message", "Đã gửi đăng nhập sang máy kia!");
            }
            throw new IOException(r.optString("error", "HTTP " + resp.statusCode));
        } catch (IOException ioe) {
            throw ioe;
        } catch (Throwable t) {
            throw new IOException("HTTP " + resp.statusCode);
        }
    }

    private static String discoverReceiver(int udpPort, int timeoutMs) {
        // Tier 1: Multi-burst UDP broadcast to 255.255.255.255 + every local subnet broadcast
        String udpFound = discoverReceiverUdp(udpPort, Math.min(1100, Math.max(700, timeoutMs / 2)));
        if (udpFound != null) return udpFound;
        // Tier 2: Guaranteed parallel /24 TCP port 18765 probe + GET /api/pair/ping handshake
        return discoverReceiverTcpScan(DEFAULT_HTTP_PORT);
    }

    private static String discoverReceiverUdp(int udpPort, int totalWaitMs) {
        DatagramSocket sock = null;
        try {
            sock = new DatagramSocket();
            sock.setBroadcast(true);
            sock.setSoTimeout(250);
            byte[] data = DISCOVER_MAGIC.getBytes("UTF-8");
            List<InetAddress> targets = discoverBroadcastAddresses();
            for (int i = 0; i < targets.size(); i++) {
                try {
                    sock.send(new DatagramPacket(data, data.length, targets.get(i), udpPort));
                } catch (Throwable ignored) {}
            }
            long start = System.currentTimeMillis();
            boolean secondBurst = false;
            byte[] rbuf = new byte[256];
            while (System.currentTimeMillis() - start < totalWaitMs) {
                if (!secondBurst && System.currentTimeMillis() - start >= 320L) {
                    secondBurst = true;
                    for (int i = 0; i < targets.size(); i++) {
                        try {
                            sock.send(new DatagramPacket(data, data.length, targets.get(i), udpPort));
                        } catch (Throwable ignored) {}
                    }
                }
                try {
                    DatagramPacket resp = new DatagramPacket(rbuf, rbuf.length);
                    sock.receive(resp);
                    String msg = new String(resp.getData(), 0, resp.getLength(), "UTF-8").trim();
                    if (msg.startsWith(REPLY_PREFIX)) {
                        String p = msg.substring(REPLY_PREFIX.length()).trim();
                        return resp.getAddress().getHostAddress() + ":" + p;
                    }
                } catch (Throwable ignored) {}
            }
        } catch (Throwable ignored) {
        } finally {
            if (sock != null) sock.close();
        }
        return null;
    }

    private static String discoverReceiverTcpScan(final int httpPort) {
        List<String> localIps = discoverLocalIps();
        List<String> prefixes = new ArrayList<String>();
        HashSet<String> selfIps = new HashSet<String>(localIps);
        for (int i = 0; i < localIps.size() && prefixes.size() < 2; i++) {
            String ip = localIps.get(i);
            String[] oct = ip.split("\\.");
            if (oct.length != 4) continue;
            try {
                int o0 = Integer.parseInt(oct[0]);
                int o1 = Integer.parseInt(oct[1]);
                boolean priv = (o0 == 10) || (o0 == 172 && o1 >= 16 && o1 <= 31) || (o0 == 192 && o1 == 168);
                if (!priv) continue;
                String pref = oct[0] + "." + oct[1] + "." + oct[2] + ".";
                if (!prefixes.contains(pref)) prefixes.add(pref);
            } catch (NumberFormatException ignored) {}
        }
        if (prefixes.isEmpty()) return null;

        final AtomicReference<String> winner = new AtomicReference<String>(null);
        final CountDownLatch found = new CountDownLatch(1);
        final ExecutorService pool = Executors.newFixedThreadPool(48);
        try {
            for (int p = 0; p < prefixes.size(); p++) {
                final String pref = prefixes.get(p);
                for (int host = 1; host <= 254; host++) {
                    final String ip = pref + host;
                    if (selfIps.contains(ip)) continue;
                    pool.execute(new Runnable() {
                        @Override public void run() {
                            if (winner.get() != null) return;
                            Socket s = null;
                            try {
                                s = new Socket();
                                s.connect(new InetSocketAddress(ip, httpPort), 350);
                                s.setSoTimeout(450);
                                OutputStream os = s.getOutputStream();
                                os.write("GET /api/pair/ping HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n".getBytes("ISO-8859-1"));
                                os.flush();
                                InputStream is = s.getInputStream();
                                byte[] buf = new byte[256];
                                int n = is.read(buf);
                                if (n > 0) {
                                    String body = new String(buf, 0, n, "UTF-8");
                                    if (body.contains("EbutYouPair") && winner.compareAndSet(null, ip + ":" + httpPort)) {
                                        found.countDown();
                                    }
                                }
                            } catch (Throwable ignored) {
                            } finally {
                                if (s != null) {
                                    try { s.close(); } catch (Throwable ignored) {}
                                }
                            }
                        }
                    });
                }
            }
            pool.shutdown();
            found.await(3200L, TimeUnit.MILLISECONDS);
        } catch (InterruptedException ignored) {
        } finally {
            pool.shutdownNow();
        }
        return winner.get();
    }

    private static List<InetAddress> discoverBroadcastAddresses() {
        List<InetAddress> out = new ArrayList<InetAddress>();
        HashSet<String> seen = new HashSet<String>();
        try {
            InetAddress limited = InetAddress.getByName("255.255.255.255");
            out.add(limited);
            seen.add(limited.getHostAddress());
        } catch (Throwable ignored) {}
        try {
            Enumeration<NetworkInterface> ifaces = NetworkInterface.getNetworkInterfaces();
            while (ifaces != null && ifaces.hasMoreElements()) {
                NetworkInterface ni = ifaces.nextElement();
                if (!ni.isUp() || ni.isLoopback()) continue;
                List<InterfaceAddress> list = ni.getInterfaceAddresses();
                for (int i = 0; i < list.size(); i++) {
                    InetAddress b = list.get(i).getBroadcast();
                    if (b != null && seen.add(b.getHostAddress())) {
                        out.add(b);
                    }
                }
            }
        } catch (Throwable ignored) {}
        return out;
    }

    public static List<String> discoverLocalIps() {
        List<String> out = new ArrayList<String>();
        try {
            Enumeration<NetworkInterface> ifaces = NetworkInterface.getNetworkInterfaces();
            while (ifaces != null && ifaces.hasMoreElements()) {
                NetworkInterface ni = ifaces.nextElement();
                if (!ni.isUp() || ni.isLoopback()) continue;
                Enumeration<InetAddress> addrs = ni.getInetAddresses();
                while (addrs.hasMoreElements()) {
                    InetAddress a = addrs.nextElement();
                    if (a instanceof Inet4Address && !a.isLoopbackAddress()) {
                        out.add(a.getHostAddress());
                    }
                }
            }
        } catch (Throwable ignored) {
        }
        return out;
    }

    private static boolean constantTimeEquals(String a, String b) {
        if (a == null || b == null || a.length() != b.length()) return false;
        int diff = 0;
        for (int i = 0; i < a.length(); i++) {
            diff |= (a.charAt(i) ^ b.charAt(i));
        }
        return diff == 0;
    }

    private static void writeJson(OutputStream out, int code, String reason, String json) throws IOException {
        writeResponse(out, code, reason, "application/json; charset=utf-8", json.getBytes("UTF-8"));
    }

    private static void writeResponse(OutputStream out, int code, String reason, String contentType, byte[] body) throws IOException {
        String hdr = "HTTP/1.1 " + code + " " + reason + "\r\n"
                + "Content-Type: " + contentType + "\r\n"
                + "Content-Length: " + body.length + "\r\n"
                + "Connection: close\r\n\r\n";
        out.write(hdr.getBytes("ISO-8859-1"));
        out.write(body);
        out.flush();
    }

    private static String buildHtmlPage() {
        return "<!doctype html><html lang='vi'><head><meta charset='utf-8'>"
                + "<meta name='viewport' content='width=device-width,initial-scale=1'>"
                + "<title>EbutYou — Đăng nhập mã 6 số</title>"
                + "<style>"
                + "body{background:#0f0f0f;color:#f1f1f1;font-family:system-ui,Segoe UI,sans-serif;margin:0;padding:24px;display:flex;justify-content:center}"
                + ".card{max-width:460px;width:100%;background:#181818;border:1px solid #272727;border-radius:16px;padding:22px}"
                + "h1{margin:0 0 6px;font-size:20px}.sub{color:#aaa;font-size:13px;margin:0 0 18px}"
                + "label{display:block;font-size:13px;font-weight:600;margin:12px 0 6px}"
                + "input[type=text],textarea{width:100%;box-sizing:border-box;background:#272727;color:#fff;border:1px solid #3a3a3a;border-radius:10px;padding:12px;font-size:15px}"
                + "#pin{font-size:24px;letter-spacing:6px;text-align:center;font-weight:700}"
                + "button{width:100%;margin-top:16px;background:#ff0033;color:#fff;border:0;border-radius:20px;padding:12px;font-size:15px;font-weight:700;cursor:pointer}"
                + "#msg{margin-top:12px;font-size:13px;text-align:center;min-height:18px}"
                + ".ok{color:#2ecc71}.err{color:#ff6b81}"
                + "</style></head><body><div class='card'>"
                + "<h1>EbutYou — Ghép đôi nhanh</h1>"
                + "<p class='sub'>Nhập mã 6 số trên điện thoại cổ &amp; chọn file cookies.txt hoặc dán Cookie để đăng nhập tức thì.</p>"
                + "<label>Mã 6 số</label><input id='pin' type='text' maxlength='7' placeholder='123 456' inputmode='numeric'>"
                + "<label>Chọn file cookies.txt (tùy chọn)</label><input id='file' type='file' accept='.txt'>"
                + "<label>Hoặc dán chuỗi Cookie</label><textarea id='cookie' rows='4' placeholder='SAPISID=...; SID=...;'></textarea>"
                + "<button id='send'>Đăng nhập sang điện thoại</button>"
                + "<div id='msg'></div></div>"
                + "<script>"
                + "document.getElementById('file').onchange=function(e){var f=e.target.files[0];if(!f)return;var r=new FileReader();r.onload=function(){document.getElementById('cookie').value=r.result;};r.readAsText(f);};"
                + "document.getElementById('send').onclick=async function(){"
                + "var m=document.getElementById('msg');m.className='';m.textContent='Đang gửi...';"
                + "try{var res=await fetch('/api/pair',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({pin:document.getElementById('pin').value,cookie:document.getElementById('cookie').value})});"
                + "var j=await res.json();m.className=j.ok?'ok':'err';m.textContent=j.message||j.error||'Lỗi';}"
                + "catch(err){m.className='err';m.textContent='Lỗi kết nối: '+err;}};"
                + "</script></body></html>";
    }

    @Override
    public synchronized void close() {
        running = false;
        if (serverSocket != null) {
            try { serverSocket.close(); } catch (Throwable ignored) {}
            serverSocket = null;
        }
        if (udpSocket != null) {
            try { udpSocket.close(); } catch (Throwable ignored) {}
            udpSocket = null;
        }
    }
}
