package com.caygao.ebutyou.api;

import com.caygao.ebutyou.net.HttpResponseData;
import com.caygao.ebutyou.net.HttpTransport;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * Self-healing pool of Invidious & Piped mirrors with sticky-winner ordering
 * and periodic discovery from notPipe.json. Zero android.* imports.
 */
public final class MirrorPool {
    private static final String DIRECTORY_URL = "http://144.31.189.129/notPipe.json";
    private static final long REFRESH_INTERVAL_MS = 30L * 60L * 1000L;

    private final List<String> invidiousMirrors = new ArrayList<String>();
    private final List<String> pipedMirrors = new ArrayList<String>();
    private volatile String customMirrorUrl = "";
    private volatile long lastRefreshMs = 0L;

    public MirrorPool() {
        // Seed live-verified Invidious mirrors (fastest clean MP4+M4A first)
        addUnique(invidiousMirrors, "http://you.dwyu.tw");
        addUnique(invidiousMirrors, "http://nate-stockhaus.amishcrabs.pics");
        addUnique(invidiousMirrors, "http://inv.violethair.org");
        addUnique(invidiousMirrors, "http://invidious.culturegremlin.club");
        addUnique(invidiousMirrors, "http://109.66.233.145");

        addUnique(pipedMirrors, "https://api.piped.private.coffee");
    }

    public synchronized void setCustomMirrorUrl(String url) {
        this.customMirrorUrl = normalize(url);
    }

    public synchronized String getCustomMirrorUrl() {
        return customMirrorUrl;
    }

    public synchronized List<String> getInvidiousMirrors() {
        List<String> out = new ArrayList<String>();
        if (customMirrorUrl.length() > 0 && !customMirrorUrl.contains("piped")) {
            addUnique(out, customMirrorUrl);
        }
        for (int i = 0; i < invidiousMirrors.size(); i++) {
            addUnique(out, invidiousMirrors.get(i));
        }
        return Collections.unmodifiableList(out);
    }

    public synchronized List<String> getPipedMirrors() {
        List<String> out = new ArrayList<String>();
        if (customMirrorUrl.length() > 0 && customMirrorUrl.contains("piped")) {
            addUnique(out, customMirrorUrl);
        }
        for (int i = 0; i < pipedMirrors.size(); i++) {
            addUnique(out, pipedMirrors.get(i));
        }
        return Collections.unmodifiableList(out);
    }

    public synchronized void reportSuccess(String url) {
        String n = normalize(url);
        if (n.length() == 0) return;
        moveFront(invidiousMirrors, n);
        moveFront(pipedMirrors, n);
    }

    public synchronized void reportFailure(String url) {
        String n = normalize(url);
        if (n.length() == 0) return;
        moveBack(invidiousMirrors, n);
        moveBack(pipedMirrors, n);
    }

    private volatile boolean refreshing = false;

    public void refreshFromDirectoryAsync(final HttpTransport http) {
        long now = System.currentTimeMillis();
        if (refreshing || (now - lastRefreshMs < REFRESH_INTERVAL_MS && lastRefreshMs > 0L)) {
            return;
        }
        refreshing = true;
        lastRefreshMs = now;
        Thread t = new Thread(new Runnable() {
            @Override
            public void run() {
                HttpResponseData resp = null;
                try {
                    resp = http.openStream("GET", DIRECTORY_URL, null, null, 4000);
                    if (resp.statusCode == 200) {
                        String json = resp.readAllUtf8(262144);
                        parseDirectoryJson(json);
                    }
                } catch (Throwable ignored) {
                    // Non-fatal: keep seeded mirrors
                } finally {
                    HttpResponseData.safeClose(resp);
                    refreshing = false;
                }
            }
        }, "EbutMirrorRefresh");
        t.setDaemon(true);
        t.start();
    }

    public void refreshFromDirectoryIfNeeded(HttpTransport http) {
        // Non-blocking: never stall search or video resolution on notPipe.json
        refreshFromDirectoryAsync(http);
    }

    public synchronized int parseDirectoryJson(String jsonStr) {
        int added = 0;
        try {
            JSONObject root = new JSONObject(jsonStr);
            JSONArray inv = root.optJSONArray("invidious");
            if (inv != null) {
                for (int i = 0; i < inv.length(); i++) {
                    String u = normalize(inv.optString(i, ""));
                    if (isUsableMirror(u) && addUnique(invidiousMirrors, u)) {
                        added++;
                    }
                }
            }
            JSONArray pip = root.optJSONArray("piped");
            if (pip != null) {
                for (int i = 0; i < pip.length(); i++) {
                    String u = normalize(pip.optString(i, ""));
                    if (isUsableMirror(u) && addUnique(pipedMirrors, u)) {
                        added++;
                    }
                }
            }
        } catch (Throwable ignored) {
        }
        return added;
    }

    private static boolean isUsableMirror(String u) {
        return u.startsWith("http://") || u.startsWith("https://");
    }

    private static boolean addUnique(List<String> list, String url) {
        String n = normalize(url);
        if (n.length() == 0 || list.contains(n)) return false;
        list.add(n);
        return true;
    }

    private static void moveFront(List<String> list, String url) {
        int idx = list.indexOf(url);
        if (idx > 0) {
            list.remove(idx);
            list.add(0, url);
        }
    }

    private static void moveBack(List<String> list, String url) {
        int idx = list.indexOf(url);
        if (idx >= 0 && idx < list.size() - 1) {
            list.remove(idx);
            list.add(url);
        }
    }

    private static String normalize(String url) {
        if (url == null) return "";
        String s = url.trim();
        while (s.endsWith("/")) s = s.substring(0, s.length() - 1);
        return s;
    }
}
