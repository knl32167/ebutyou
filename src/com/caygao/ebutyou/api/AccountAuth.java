package com.caygao.ebutyou.api;

import com.caygao.ebutyou.net.HttpResponseData;
import com.caygao.ebutyou.net.HttpTransport;

import org.json.JSONObject;

import java.io.IOException;
import java.net.URLEncoder;
import java.security.MessageDigest;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;

/**
 * WebView-free authentication helpers for Android 2.3+ through Android 16:
 *  1) Cookie / Netscape cookies.txt -> SAPISIDHASH authorization header (for InnerTube WEB)
 *  2) OAuth 2.0 Device Authorization Grant (TV flow, https://www.google.com/device, BYO Client ID)
 */
public final class AccountAuth {
    public static final String ORIGIN_YT = "https://www.youtube.com";
    public static final String OAUTH_SCOPE_READONLY = "https://www.googleapis.com/auth/youtube.readonly";
    public static final String DEVICE_CODE_URL = "https://oauth2.googleapis.com/device/code";
    public static final String TOKEN_URL = "https://oauth2.googleapis.com/token";

    public static final class DeviceCodeResult {
        public final String deviceCode;
        public final String userCode;
        public final String verificationUrl;
        public final int intervalSec;
        public final int expiresInSec;

        public DeviceCodeResult(String deviceCode, String userCode, String verificationUrl, int intervalSec, int expiresInSec) {
            this.deviceCode = deviceCode;
            this.userCode = userCode;
            this.verificationUrl = verificationUrl;
            this.intervalSec = intervalSec > 0 ? intervalSec : 5;
            this.expiresInSec = expiresInSec > 0 ? expiresInSec : 1800;
        }
    }

    public static final class TokenResult {
        public final String accessToken;
        public final String refreshToken;
        public final long expiresAtEpochSec;
        public final String error;

        public TokenResult(String accessToken, String refreshToken, long expiresAtEpochSec, String error) {
            this.accessToken = accessToken == null ? "" : accessToken;
            this.refreshToken = refreshToken == null ? "" : refreshToken;
            this.expiresAtEpochSec = expiresAtEpochSec;
            this.error = error == null ? "" : error;
        }

        public boolean isOk() {
            return accessToken.length() > 0;
        }
    }

    private AccountAuth() {}

    /**
     * Parses either a raw HTTP `Cookie:` header string OR a Netscape `cookies.txt` file
     * into a normalized `name=value; name2=value2` Cookie header string.
     */
    public static String parseCookieInput(String rawInput) {
        if (rawInput == null) return "";
        String trimmed = rawInput.trim();
        if (trimmed.length() == 0) return "";

        Map<String, String> cookies = new LinkedHashMap<String, String>();
        // Strip optional "Cookie:" prefix
        if (trimmed.toLowerCase(Locale.US).startsWith("cookie:")) {
            trimmed = trimmed.substring(7).trim();
        }

        // Detect Netscape cookies.txt format (tab-separated >= 7 columns)
        if (trimmed.indexOf('\t') >= 0) {
            String[] lines = trimmed.split("\r?\n");
            for (int i = 0; i < lines.length; i++) {
                String line = lines[i].trim();
                if (line.length() == 0) continue;
                if (line.startsWith("#") && !line.startsWith("#HttpOnly_")) continue;
                if (line.startsWith("#HttpOnly_")) {
                    line = line.substring(10);
                }
                String[] cols = line.split("\t");
                if (cols.length >= 7) {
                    String domain = cols[0].toLowerCase(Locale.US);
                    if (domain.contains("youtube") || domain.contains("google")) {
                        String name = cols[5].trim();
                        String value = cols[6].trim();
                        if (name.length() > 0) {
                            cookies.put(name, value);
                        }
                    }
                }
            }
        } else {
            String[] pairs = trimmed.split(";");
            for (int i = 0; i < pairs.length; i++) {
                String p = pairs[i].trim();
                int eq = p.indexOf('=');
                if (eq > 0) {
                    String name = p.substring(0, eq).trim();
                    String value = p.substring(eq + 1).trim();
                    if (name.length() > 0) {
                        cookies.put(name, value);
                    }
                }
            }
        }

        StringBuilder out = new StringBuilder();
        for (Map.Entry<String, String> e : cookies.entrySet()) {
            if (out.length() > 0) out.append("; ");
            out.append(e.getKey()).append('=').append(e.getValue());
        }
        return out.toString();
    }

    public static String extractSapisid(String cookieHeader) {
        if (cookieHeader == null || cookieHeader.length() == 0) return "";
        String fallback = "";
        String[] pairs = cookieHeader.split(";");
        for (int i = 0; i < pairs.length; i++) {
            String p = pairs[i].trim();
            int eq = p.indexOf('=');
            if (eq <= 0) continue;
            String name = p.substring(0, eq).trim();
            String value = p.substring(eq + 1).trim();
            if ("SAPISID".equals(name) && value.length() > 0) {
                return value;
            }
            if (("__Secure-3PAPISID".equals(name) || "__Secure-1PAPISID".equals(name)) && value.length() > 0) {
                fallback = value;
            }
        }
        return fallback;
    }

    public static String buildSapisidHash(String sapisid, String origin, long epochSec) {
        if (sapisid == null || sapisid.length() == 0) return "";
        String orig = (origin == null || origin.length() == 0) ? ORIGIN_YT : origin;
        String input = epochSec + " " + sapisid + " " + orig;
        String digest = sha1Hex(input);
        return "SAPISIDHASH " + epochSec + "_" + digest;
    }

    public static void applyCookieAuthHeaders(Map<String, String> headers, String cookieHeader) {
        if (headers == null || cookieHeader == null || cookieHeader.trim().length() == 0) return;
        String normalized = parseCookieInput(cookieHeader);
        if (normalized.length() == 0) return;
        headers.put("Cookie", normalized);
        String sapisid = extractSapisid(normalized);
        if (sapisid.length() > 0) {
            long now = System.currentTimeMillis() / 1000L;
            headers.put("Authorization", buildSapisidHash(sapisid, ORIGIN_YT, now));
            headers.put("X-Origin", ORIGIN_YT);
            headers.put("Origin", ORIGIN_YT);
            headers.put("X-Goog-AuthUser", "0");
        }
    }

    public static boolean hasValidCookie(String cookieHeader) {
        return extractSapisid(parseCookieInput(cookieHeader)).length() > 0;
    }

    public static DeviceCodeResult requestDeviceCode(HttpTransport http, String clientId) throws Exception {
        String body = "client_id=" + enc(clientId.trim())
                + "&scope=" + enc(OAUTH_SCOPE_READONLY);
        Map<String, String> headers = new HashMap<String, String>();
        headers.put("Content-Type", "application/x-www-form-urlencoded");
        HttpResponseData resp = http.openStream("POST", DEVICE_CODE_URL, headers, body.getBytes("UTF-8"), 15000);
        String text = resp.readAllUtf8(262144);
        JSONObject j = new JSONObject(text);
        if (resp.statusCode >= 400 || !j.has("device_code")) {
            throw new IOException(j.optString("error_description", j.optString("error", "HTTP " + resp.statusCode)));
        }
        return new DeviceCodeResult(
                j.getString("device_code"),
                j.getString("user_code"),
                j.optString("verification_url", "https://www.google.com/device"),
                j.optInt("interval", 5),
                j.optInt("expires_in", 1800)
        );
    }

    public static TokenResult pollDeviceToken(HttpTransport http, String clientId, String clientSecret, String deviceCode)
            throws Exception {
        String body = "client_id=" + enc(clientId.trim())
                + "&client_secret=" + enc(clientSecret == null ? "" : clientSecret.trim())
                + "&device_code=" + enc(deviceCode.trim())
                + "&grant_type=" + enc("urn:ietf:params:oauth:grant-type:device_code");
        Map<String, String> headers = new HashMap<String, String>();
        headers.put("Content-Type", "application/x-www-form-urlencoded");
        HttpResponseData resp = http.openStream("POST", TOKEN_URL, headers, body.getBytes("UTF-8"), 15000);
        String text = resp.readAllUtf8(262144);
        JSONObject j = new JSONObject(text);
        if (j.has("access_token")) {
            long exp = (System.currentTimeMillis() / 1000L) + j.optLong("expires_in", 3600L);
            return new TokenResult(
                    j.getString("access_token"),
                    j.optString("refresh_token", ""),
                    exp,
                    ""
            );
        }
        return new TokenResult("", "", 0L, j.optString("error", "HTTP " + resp.statusCode));
    }

    public static TokenResult refreshAccessToken(HttpTransport http, String clientId, String clientSecret, String refreshToken)
            throws Exception {
        String body = "client_id=" + enc(clientId.trim())
                + "&client_secret=" + enc(clientSecret == null ? "" : clientSecret.trim())
                + "&refresh_token=" + enc(refreshToken.trim())
                + "&grant_type=refresh_token";
        Map<String, String> headers = new HashMap<String, String>();
        headers.put("Content-Type", "application/x-www-form-urlencoded");
        HttpResponseData resp = http.openStream("POST", TOKEN_URL, headers, body.getBytes("UTF-8"), 15000);
        String text = resp.readAllUtf8(262144);
        JSONObject j = new JSONObject(text);
        if (j.has("access_token")) {
            long exp = (System.currentTimeMillis() / 1000L) + j.optLong("expires_in", 3600L);
            return new TokenResult(
                    j.getString("access_token"),
                    j.optString("refresh_token", refreshToken),
                    exp,
                    ""
            );
        }
        return new TokenResult("", "", 0L, j.optString("error_description", j.optString("error", "HTTP " + resp.statusCode)));
    }

    public static String sha1Hex(String input) {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-1");
            byte[] d = md.digest(input.getBytes("UTF-8"));
            StringBuilder sb = new StringBuilder(d.length * 2);
            for (int i = 0; i < d.length; i++) {
                int v = d[i] & 0xFF;
                if (v < 16) sb.append('0');
                sb.append(Integer.toHexString(v));
            }
            return sb.toString();
        } catch (Throwable t) {
            return "";
        }
    }

    private static String enc(String s) throws IOException {
        return URLEncoder.encode(s, "UTF-8");
    }
}
