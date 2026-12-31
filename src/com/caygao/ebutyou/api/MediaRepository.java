package com.caygao.ebutyou.api;

import com.caygao.ebutyou.net.HttpResponseData;
import com.caygao.ebutyou.net.HttpTransport;

import org.json.JSONObject;

import java.io.IOException;
import java.net.URLEncoder;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/**
 * High-speed standalone media resolver:
 *  - Skips InnerTube /player for 10 min after LOGIN_REQUIRED bot check (0ms overhead).
 *  - Races top 3 Invidious mirrors in parallel (~900ms vs 6s+ sequential stall).
 *  - Prefers fast ~48KB Invidious search (1s) over ~518KB InnerTube WEB search (2.1s+), with fallback.
 * Zero android.* imports — 100% JVM unit-testable.
 */
public final class MediaRepository {
    private static final String YT_BASE = "https://www.youtube.com";
    private static final String UA_WEB =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36";
    private static final String UA_VR =
            "com.google.android.apps.youtube.vr.oculus/1.61.48 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";
    private static final String UA_IOS =
            "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
    private static final int RACE_COUNT = 3;
    private static final long BOT_BLOCK_COOLDOWN_MS = 10L * 60L * 1000L;

    private final HttpTransport http;
    private final MirrorPool mirrorPool = new MirrorPool();
    private final ExecutorService racePool = Executors.newFixedThreadPool(6, new java.util.concurrent.ThreadFactory() {
        @Override
        public Thread newThread(Runnable r) {
            Thread t = new Thread(r, "EbutMirrorRace");
            t.setDaemon(true);
            return t;
        }
    });
    private volatile String visitorData = "";
    private volatile String authCookie = "";
    private volatile long innerTubeBotBlockedUntilMs = 0L;

    public MediaRepository(HttpTransport http) {
        this.http = http;
    }

    public void setAuthCookie(String cookie) {
        this.authCookie = cookie == null ? "" : cookie.trim();
        if (this.authCookie.length() > 0) {
            this.innerTubeBotBlockedUntilMs = 0L;
        }
    }

    public void setCustomMirrorUrl(String url) {
        mirrorPool.setCustomMirrorUrl(url);
    }

    public MirrorPool getMirrorPool() {
        return mirrorPool;
    }

    private static final String[][] WHOLESOME_HOME_POOL = new String[][]{
            new String[]{
                    "kiến thức thú vị khoa học giáo dục",
                    "phim hoạt hình doraemon tiếng việt",
                    "nhạc acoustic chill việt nam"
            },
            new String[]{
                    "khám phá khoa học thiên nhiên thuyết minh",
                    "phim hoạt hình ngắn vui nhộn gia đình",
                    "nhạc nhẹ thư giãn piano guitar"
            },
            new String[]{
                    "lịch sử thế giới thú vị dễ hiểu",
                    "hoạt hình ghibli anime hay nhất",
                    "MV nhạc trẻ việt nam nhẹ nhàng"
            },
            new String[]{
                    "kỹ năng sống học tiếng anh giao tiếp",
                    "hoạt hình thiếu nhi cổ tích việt nam",
                    "nhạc không lời tập trung làm việc"
            },
            new String[]{
                    "vũ trụ khoa học công nghệ khám phá",
                    "phim hoạt hình 3d vui nhộn",
                    "nhạc bolero trữ tình acoustic"
            }
    };

    private static final String[] HOME_BLOCKED_TERMS = new String[]{
            "kinh dị", "kinh di", "ma ám", "ma am", "ám ảnh", "am anh",
            "rùng rợn", "rung ron", "ác quỷ", "xác chết", "máu me",
            "giang hồ", "giang ho", "đâm chém", "đánh nhau", "bạo lực", "bao luc",
            "bóc phốt", "boc phot", "chửi nhau", "scandal",
            "cờ bạc", "tài xỉu", "cá độ", "18+", "khiêu dâm",
            "horror", "creepy", "creepypasta", "gore", "scary", "haunted",
            "ghost story", "murder", "jumpscare", "paranormal"
    };

    public static boolean isCleanHomeVideo(VideoModels.VideoItem v) {
        if (v == null || v.id.trim().length() == 0 || v.isLive
                || v.durationText.trim().length() == 0 || "LIVE".equalsIgnoreCase(v.durationText.trim())) {
            return false;
        }
        String hay = (v.title + " " + v.channel).toLowerCase(java.util.Locale.US);
        for (int i = 0; i < HOME_BLOCKED_TERMS.length; i++) {
            if (hay.contains(HOME_BLOCKED_TERMS[i])) return false;
        }
        return true;
    }

    public static List<String> selectHomeQueries(List<String> habitSeeds, int pageNum, int[] outInvPage) {
        int p = Math.max(1, pageNum);
        int poolIdx = (p - 1) % WHOLESOME_HOME_POOL.length;
        List<String> out = new ArrayList<String>(3);
        if (habitSeeds == null || habitSeeds.isEmpty()) {
            out.add(WHOLESOME_HOME_POOL[poolIdx][0]);
            out.add(WHOLESOME_HOME_POOL[poolIdx][1]);
            out.add(WHOLESOME_HOME_POOL[poolIdx][2]);
            if (outInvPage != null && outInvPage.length > 0) {
                outInvPage[0] = ((p - 1) / WHOLESOME_HOME_POOL.length) + 1;
            }
            return out;
        }
        int n = habitSeeds.size();
        int i0 = (p - 1) % n;
        int i1 = (p - 1 + Math.max(1, n / 2)) % n;
        out.add(habitSeeds.get(i0));
        if (n > 1 && i1 != i0) {
            out.add(habitSeeds.get(i1));
        } else {
            out.add(WHOLESOME_HOME_POOL[poolIdx][0]);
        }
        out.add(WHOLESOME_HOME_POOL[poolIdx][p % 3]);
        if (outInvPage != null && outInvPage.length > 0) {
            outInvPage[0] = ((p - 1) / n) + 1;
        }
        return out;
    }

    private static int parsePageToken(String cont, String prefix) {
        if (cont == null || !cont.startsWith(prefix)) return -1;
        try {
            int n = Integer.parseInt(cont.substring(prefix.length()).trim());
            return n >= 1 ? n : -1;
        } catch (Throwable ignored) {
            return -1;
        }
    }

    private static List<VideoModels.VideoItem> filterCleanHome(List<VideoModels.VideoItem> items) {
        List<VideoModels.VideoItem> out = new ArrayList<VideoModels.VideoItem>();
        if (items == null) return out;
        for (int i = 0; i < items.size(); i++) {
            VideoModels.VideoItem v = items.get(i);
            if (isCleanHomeVideo(v)) out.add(v);
        }
        return out;
    }

    private static List<VideoModels.VideoItem> interleaveDedup(List<List<VideoModels.VideoItem>> lists, int limit) {
        List<VideoModels.VideoItem> out = new ArrayList<VideoModels.VideoItem>(limit);
        java.util.HashSet<String> seen = new java.util.HashSet<String>();
        int maxLen = 0;
        for (int i = 0; i < lists.size(); i++) {
            if (lists.get(i).size() > maxLen) maxLen = lists.get(i).size();
        }
        for (int row = 0; row < maxLen; row++) {
            for (int col = 0; col < lists.size(); col++) {
                List<VideoModels.VideoItem> l = lists.get(col);
                if (row < l.size()) {
                    VideoModels.VideoItem v = l.get(row);
                    if (seen.add(v.id)) {
                        out.add(v);
                        if (out.size() >= limit) return out;
                    }
                }
            }
        }
        return out;
    }

    public VideoModels.FeedPage fetchHomeFeed(String categoryQuery, String continuation) throws Exception {
        return fetchHomeFeed(categoryQuery, continuation, null);
    }

    public VideoModels.FeedPage fetchHomeFeed(String categoryQuery, String continuation, List<String> habitSeeds) throws Exception {
        if (categoryQuery != null && categoryQuery.trim().length() > 0) {
            return searchVideos(categoryQuery.trim(), continuation);
        }
        String c = continuation == null ? "" : continuation;
        boolean isSynthetic = c.startsWith("home_p:");

        // Signed-in users get InnerTube personalized Home first
        if (authCookie.length() > 0 && !isSynthetic) {
            try {
                JSONObject payload = new JSONObject();
                payload.put("context", buildWebContext());
                if (c.length() > 0) {
                    payload.put("continuation", c);
                } else {
                    payload.put("browseId", "FEwhat_to_watch");
                }
                String json = postInnerTube("/youtubei/v1/browse?prettyPrint=false", payload, UA_WEB, true, 10000);
                VideoModels.FeedPage page = InnerTubeParser.parseFeedResponse(json, "InnerTube");
                if (page.visitorData.length() > 0) visitorData = page.visitorData;
                List<VideoModels.VideoItem> clean = filterCleanHome(page.items);
                if (clean.size() >= 4) {
                    String nextCont = page.continuation.length() > 0 ? page.continuation : "home_p:2";
                    return new VideoModels.FeedPage(clean, nextCont, page.visitorData, page.sourceUsed);
                }
            } catch (Throwable ignored) {
            }
        }

        int pageNum = parsePageToken(c, "home_p:");
        if (pageNum < 1) pageNum = 1;
        return fetchWholesomeOrHabitHome(habitSeeds, pageNum);
    }

    private VideoModels.FeedPage fetchWholesomeOrHabitHome(List<String> habitSeeds, int pageNum) throws Exception {
        mirrorPool.refreshFromDirectoryAsync(http);
        int[] invPageBox = new int[]{1};
        final List<String> queries = selectHomeQueries(habitSeeds, pageNum, invPageBox);
        final int invPage = invPageBox[0];

        final List<List<VideoModels.VideoItem>> buckets = new ArrayList<List<VideoModels.VideoItem>>(queries.size());
        for (int i = 0; i < queries.size(); i++) {
            buckets.add(new ArrayList<VideoModels.VideoItem>());
        }
        final CountDownLatch latch = new CountDownLatch(queries.size());
        for (int i = 0; i < queries.size(); i++) {
            final int idx = i;
            final String q = queries.get(i);
            racePool.execute(new Runnable() {
                @Override public void run() {
                    try {
                        VideoModels.FeedPage fp = raceInvidiousSearch(q, invPage);
                        if (fp != null && !fp.items.isEmpty()) {
                            buckets.set(idx, filterCleanHome(fp.items));
                        }
                    } catch (Throwable ignored) {
                    } finally {
                        latch.countDown();
                    }
                }
            });
        }
        try {
            latch.await(6500L, TimeUnit.MILLISECONDS);
        } catch (InterruptedException ignored) {
        }
        List<VideoModels.VideoItem> merged = interleaveDedup(buckets, 24);
        String src = (habitSeeds == null || habitSeeds.isEmpty())
                ? "Đề xuất Giáo dục • Hoạt hình • Âm nhạc"
                : "Đề xuất theo thói quen của bạn";
        if (!merged.isEmpty()) {
            String nextCont = pageNum < 25 ? ("home_p:" + (pageNum + 1)) : "";
            return new VideoModels.FeedPage(merged, nextCont, visitorData, src);
        }
        VideoModels.FeedPage fb = searchVideos("nhạc acoustic chill việt nam", "inv_p:" + invPage);
        List<VideoModels.VideoItem> cleanFb = filterCleanHome(fb.items);
        if (cleanFb.isEmpty()) cleanFb = fb.items;
        String nextCont = pageNum < 25 ? ("home_p:" + (pageNum + 1)) : "";
        return new VideoModels.FeedPage(cleanFb, nextCont, fb.visitorData, src);
    }

    public VideoModels.FeedPage fetchExploreFeed() throws Exception {
        return fetchExploreFeed("");
    }

    public VideoModels.FeedPage fetchExploreFeed(String continuation) throws Exception {
        int pageNum = parsePageToken(continuation, "exp_p:");
        if (pageNum < 1) pageNum = 1;
        if (pageNum == 1) {
            try {
                VideoModels.FeedPage p = fetchTrendingFromMirrors();
                List<VideoModels.VideoItem> clean = filterCleanHome(p.items);
                if (clean.size() >= 6) {
                    return new VideoModels.FeedPage(clean, "exp_p:2", p.visitorData, p.sourceUsed);
                }
            } catch (Throwable ignored) {
            }
        }
        final String[] qPool = new String[]{
                "nhạc trẻ việt nam nổi bật",
                "khoa học công nghệ thú vị",
                "hoạt hình giải trí hay"
        };
        final List<List<VideoModels.VideoItem>> buckets = new ArrayList<List<VideoModels.VideoItem>>(3);
        for (int i = 0; i < 3; i++) buckets.add(new ArrayList<VideoModels.VideoItem>());
        final CountDownLatch latch = new CountDownLatch(3);
        final int targetPage = pageNum;
        for (int i = 0; i < 3; i++) {
            final int idx = i;
            racePool.execute(new Runnable() {
                @Override public void run() {
                    try {
                        VideoModels.FeedPage fp = raceInvidiousSearch(qPool[idx], targetPage);
                        if (fp != null && !fp.items.isEmpty()) {
                            buckets.set(idx, filterCleanHome(fp.items));
                        }
                    } catch (Throwable ignored) {
                    } finally {
                        latch.countDown();
                    }
                }
            });
        }
        try {
            latch.await(6500L, TimeUnit.MILLISECONDS);
        } catch (InterruptedException ignored) {
        }
        List<VideoModels.VideoItem> merged = interleaveDedup(buckets, 24);
        if (!merged.isEmpty()) {
            String nextCont = pageNum < 25 ? ("exp_p:" + (pageNum + 1)) : "";
            return new VideoModels.FeedPage(merged, nextCont, visitorData, "Khám phá & Thịnh hành");
        }
        return searchVideos("nhạc acoustic việt nam hay nhất", "inv_p:" + pageNum);
    }

    public VideoModels.PlaylistPage fetchPlaylist(final String listId) throws Exception {
        if (listId == null || listId.trim().length() == 0) {
            throw new IOException("Mã playlist rỗng");
        }
        final String lid = listId.trim();
        mirrorPool.refreshFromDirectoryAsync(http);
        List<String> mirrors = mirrorPool.getInvidiousMirrors();
        int n = Math.min(RACE_COUNT, mirrors.size());
        if (n > 0) {
            final CountDownLatch done = new CountDownLatch(1);
            final AtomicInteger remaining = new AtomicInteger(n);
            final AtomicReference<VideoModels.PlaylistPage> winner = new AtomicReference<VideoModels.PlaylistPage>();
            for (int i = 0; i < n; i++) {
                final String base = mirrors.get(i);
                racePool.execute(new Runnable() {
                    @Override public void run() {
                        HttpResponseData resp = null;
                        try {
                            resp = http.openStream("GET", base + "/api/v1/playlists/" + lid, defaultGetHeaders(), null, 7000);
                            if (resp.statusCode >= 200 && resp.statusCode < 300) {
                                String body = resp.readAllUtf8(2 * 1024 * 1024);
                                VideoModels.PlaylistPage pl = InvidiousParser.parsePlaylist(body, lid, "Invidious");
                                if (!pl.items.isEmpty()) {
                                    mirrorPool.reportSuccess(base);
                                    if (winner.compareAndSet(null, pl)) done.countDown();
                                    return;
                                }
                            }
                            mirrorPool.reportFailure(base);
                        } catch (Throwable ignored) {
                            mirrorPool.reportFailure(base);
                        } finally {
                            HttpResponseData.safeClose(resp);
                            if (remaining.decrementAndGet() == 0) done.countDown();
                        }
                    }
                });
            }
            done.await(9000, TimeUnit.MILLISECONDS);
            VideoModels.PlaylistPage pl = winner.get();
            if (pl != null) return pl;
        }
        throw new IOException("Không tải được danh sách phát (playlist).");
    }

    public VideoModels.FeedPage searchVideos(String query, String continuation) throws Exception {
        String c = continuation == null ? "" : continuation;
        boolean isInvPage = c.startsWith("inv_p:");
        // Fast path: paginated Invidious search (~48KB, ~1s per page!)
        if (c.length() == 0 || isInvPage) {
            int pageNum = parsePageToken(c, "inv_p:");
            if (pageNum < 1) pageNum = 1;
            mirrorPool.refreshFromDirectoryAsync(http);
            VideoModels.FeedPage fast = raceInvidiousSearch(query, pageNum);
            if (fast != null && !fast.items.isEmpty()) {
                String nextCont = pageNum < 20 ? ("inv_p:" + (pageNum + 1)) : "";
                return new VideoModels.FeedPage(fast.items, nextCont, fast.visitorData, fast.sourceUsed);
            }
        }
        // Fallback / pagination: InnerTube WEB search
        try {
            JSONObject payload = new JSONObject();
            payload.put("context", buildWebContext());
            if (c.length() > 0 && !isInvPage) {
                payload.put("continuation", c);
            } else {
                payload.put("query", query);
            }
            String json = postInnerTube("/youtubei/v1/search?prettyPrint=false", payload, UA_WEB, true, 10000);
            VideoModels.FeedPage page = InnerTubeParser.parseFeedResponse(json, "InnerTube");
            if (page.visitorData.length() > 0) visitorData = page.visitorData;
            if (!page.items.isEmpty()) return page;
        } catch (Throwable ignored) {
        }
        // Last fallback: Piped
        String encQ = URLEncoder.encode(query, "UTF-8");
        List<String> pips = mirrorPool.getPipedMirrors();
        for (int i = 0; i < pips.size(); i++) {
            String m = pips.get(i);
            HttpResponseData resp = null;
            try {
                resp = http.openStream("GET", m + "/search?q=" + encQ + "&filter=videos", defaultGetHeaders(), null, 6000);
                if (resp.statusCode == 200) {
                    String body = resp.readAllUtf8(2 * 1024 * 1024);
                    VideoModels.FeedPage p = PipedParser.parsePipedSearch(body, "Piped");
                    if (!p.items.isEmpty()) {
                        mirrorPool.reportSuccess(m);
                        return p;
                    }
                }
                mirrorPool.reportFailure(m);
            } catch (Throwable t) {
                mirrorPool.reportFailure(m);
            } finally {
                HttpResponseData.safeClose(resp);
            }
        }
        throw new IOException("Không tải được kết quả tìm kiếm.");
    }

    private VideoModels.FeedPage raceInvidiousSearch(String query, int pageNum) {
        List<String> invs = mirrorPool.getInvidiousMirrors();
        int n = Math.min(RACE_COUNT, invs.size());
        if (n == 0) return null;
        final String encQ;
        try {
            encQ = URLEncoder.encode(query, "UTF-8");
        } catch (Throwable t) {
            return null;
        }
        final String pageSuffix = pageNum > 1 ? ("&page=" + pageNum) : "";
        final CountDownLatch done = new CountDownLatch(1);
        final AtomicInteger remaining = new AtomicInteger(n);
        final AtomicReference<VideoModels.FeedPage> winner = new AtomicReference<VideoModels.FeedPage>(null);

        for (int i = 0; i < n; i++) {
            final String mirror = invs.get(i);
            racePool.execute(new Runnable() {
                @Override
                public void run() {
                    HttpResponseData resp = null;
                    try {
                        resp = http.openStream("GET", mirror + "/api/v1/search?q=" + encQ + "&type=video" + pageSuffix,
                                defaultGetHeaders(), null, 5000);
                        if (resp.statusCode == 200) {
                            String body = resp.readAllUtf8(1024 * 1024);
                            VideoModels.FeedPage p = InvidiousParser.parseSearchOrTrending(body, "Invidious");
                            if (!p.items.isEmpty() && winner.compareAndSet(null, p)) {
                                mirrorPool.reportSuccess(mirror);
                                done.countDown();
                                return;
                            }
                        } else {
                            mirrorPool.reportFailure(mirror);
                        }
                    } catch (Throwable t) {
                        mirrorPool.reportFailure(mirror);
                    } finally {
                        HttpResponseData.safeClose(resp);
                        if (remaining.decrementAndGet() == 0) done.countDown();
                    }
                }
            });
        }
        try {
            done.await(5500L, TimeUnit.MILLISECONDS);
        } catch (InterruptedException ignored) {
        }
        return winner.get();
    }

    private VideoModels.FeedPage fetchTrendingFromMirrors() throws Exception {
        mirrorPool.refreshFromDirectoryAsync(http);
        List<String> invs = mirrorPool.getInvidiousMirrors();
        int n = Math.min(RACE_COUNT, invs.size());
        if (n > 0) {
            final CountDownLatch done = new CountDownLatch(1);
            final AtomicInteger remaining = new AtomicInteger(n);
            final AtomicReference<VideoModels.FeedPage> winner = new AtomicReference<VideoModels.FeedPage>(null);
            for (int i = 0; i < n; i++) {
                final String mirror = invs.get(i);
                racePool.execute(new Runnable() {
                    @Override
                    public void run() {
                        HttpResponseData resp = null;
                        try {
                            resp = http.openStream("GET", mirror + "/api/v1/trending?region=VN", defaultGetHeaders(), null, 5000);
                            if (resp.statusCode == 200) {
                                String body = resp.readAllUtf8(1536 * 1024);
                                VideoModels.FeedPage p = InvidiousParser.parseSearchOrTrending(body, "Invidious");
                                if (!p.items.isEmpty() && winner.compareAndSet(null, p)) {
                                    mirrorPool.reportSuccess(mirror);
                                    done.countDown();
                                    return;
                                }
                            } else {
                                mirrorPool.reportFailure(mirror);
                            }
                        } catch (Throwable t) {
                            mirrorPool.reportFailure(mirror);
                        } finally {
                            HttpResponseData.safeClose(resp);
                            if (remaining.decrementAndGet() == 0) done.countDown();
                        }
                    }
                });
            }
            try {
                done.await(5500L, TimeUnit.MILLISECONDS);
            } catch (InterruptedException ignored) {
            }
            VideoModels.FeedPage res = winner.get();
            if (res != null && !res.items.isEmpty()) return res;
        }
        List<String> pips = mirrorPool.getPipedMirrors();
        for (int i = 0; i < pips.size(); i++) {
            String m = pips.get(i);
            HttpResponseData resp = null;
            try {
                resp = http.openStream("GET", m + "/trending?region=VN", defaultGetHeaders(), null, 6000);
                if (resp.statusCode == 200) {
                    String body = resp.readAllUtf8(2 * 1024 * 1024);
                    VideoModels.FeedPage p = PipedParser.parsePipedTrending(body, "Piped");
                    if (!p.items.isEmpty()) {
                        mirrorPool.reportSuccess(m);
                        return p;
                    }
                }
                mirrorPool.reportFailure(m);
            } catch (Throwable t) {
                mirrorPool.reportFailure(m);
            } finally {
                HttpResponseData.safeClose(resp);
            }
        }
        throw new IOException("Không tải được bảng thịnh hành.");
    }

    public List<String> fetchSuggestions(String query) {
        if (query == null || query.trim().length() == 0) return new ArrayList<String>();
        try {
            String url = "https://suggestqueries.google.com/complete/search?client=firefox&ds=yt&hl=vi&q="
                    + URLEncoder.encode(query.trim(), "UTF-8");
            HttpResponseData resp = http.openStream("GET", url, defaultGetHeaders(), null, 5000);
            String body = resp.readAllUtf8(65536);
            return InnerTubeParser.parseSearchSuggestions(body);
        } catch (Throwable t) {
            return new ArrayList<String>();
        }
    }

    public VideoModels.VideoDetails resolveVideoDetails(VideoModels.VideoItem baseItem) throws Exception {
        String videoId = baseItem.id;
        List<VideoModels.StreamOption> allStreams = new ArrayList<VideoModels.StreamOption>();
        VideoModels.VideoItem mergedMeta = baseItem;
        String description = "";
        String subCount = "";
        String status = "";
        String reason = "";
        String sourceUsed = "";
        List<VideoModels.VideoItem> related = new ArrayList<VideoModels.VideoItem>();

        long now = System.currentTimeMillis();
        boolean skipInnerTubePlayer = (authCookie.length() == 0 && now < innerTubeBotBlockedUntilMs);

        // Tier 1: InnerTube ANDROID_VR (skipped for 10 min after LOGIN_REQUIRED to save ~1.2s per video!)
        if (!skipInnerTubePlayer) {
            try {
                String vrJson = fetchPlayerJson(videoId, buildVrContext(), UA_VR);
                status = InnerTubeParser.parsePlayabilityStatus(vrJson);
                reason = InnerTubeParser.parsePlayabilityReason(vrJson);
                if ("LOGIN_REQUIRED".equals(status) && authCookie.length() == 0) {
                    innerTubeBotBlockedUntilMs = now + BOT_BLOCK_COOLDOWN_MS;
                }
                mergedMeta = InnerTubeParser.parseVideoMetadataFromPlayer(vrJson, mergedMeta);
                description = InnerTubeParser.parseDescriptionFromPlayer(vrJson);
                List<VideoModels.StreamOption> vrStreams = InnerTubeParser.parsePlayerStreams(vrJson, UA_VR, "InnerTube-VR");
                if (!vrStreams.isEmpty()) {
                    allStreams.addAll(vrStreams);
                    sourceUsed = "InnerTube-VR";
                }
            } catch (Throwable ignored) {
            }
        }

        // Tier 2: InnerTube IOS (only if VR wasn't blocked by LOGIN_REQUIRED)
        boolean skipIos = skipInnerTubePlayer || ("LOGIN_REQUIRED".equals(status) && authCookie.length() == 0);
        if (!skipIos && (allStreams.isEmpty() || !hasHlsStream(allStreams))) {
            try {
                String iosJson = fetchPlayerJson(videoId, buildIosContext(), UA_IOS);
                if (status.length() == 0) {
                    status = InnerTubeParser.parsePlayabilityStatus(iosJson);
                    reason = InnerTubeParser.parsePlayabilityReason(iosJson);
                }
                if (mergedMeta.title.length() == 0) {
                    mergedMeta = InnerTubeParser.parseVideoMetadataFromPlayer(iosJson, mergedMeta);
                }
                if (description.length() == 0) {
                    description = InnerTubeParser.parseDescriptionFromPlayer(iosJson);
                }
                List<VideoModels.StreamOption> iosStreams = InnerTubeParser.parsePlayerStreams(iosJson, UA_IOS, "InnerTube-IOS");
                if (!iosStreams.isEmpty()) {
                    allStreams.addAll(iosStreams);
                    if (sourceUsed.length() == 0) sourceUsed = "InnerTube-IOS";
                }
            } catch (Throwable ignored) {
            }
        }

        // Tier 3: PARALLEL RACE top 3 Invidious mirrors (~900ms instead of 6s+ sequential!)
        if (allStreams.isEmpty()) {
            mirrorPool.refreshFromDirectoryAsync(http);
            VideoModels.VideoDetails invD = raceInvidiousVideo(videoId);
            if (invD != null && !invD.streams.isEmpty()) {
                return invD;
            }
        }

        // Tier 4: Piped mirror pool fallback
        if (allStreams.isEmpty()) {
            List<String> pips = mirrorPool.getPipedMirrors();
            for (int i = 0; i < pips.size(); i++) {
                String m = pips.get(i);
                HttpResponseData resp = null;
                try {
                    resp = http.openStream("GET", m + "/streams/" + videoId, defaultGetHeaders(), null, 6000);
                    if (resp.statusCode == 200) {
                        String body = resp.readAllUtf8(2 * 1024 * 1024);
                        VideoModels.VideoDetails pd = PipedParser.parsePipedStreams(body, videoId, "Piped");
                        if (!pd.streams.isEmpty()) {
                            mirrorPool.reportSuccess(m);
                            return pd;
                        }
                    }
                    mirrorPool.reportFailure(m);
                } catch (Throwable t) {
                    mirrorPool.reportFailure(m);
                } finally {
                    HttpResponseData.safeClose(resp);
                }
            }
        }

        return new VideoModels.VideoDetails(
                mergedMeta, description, subCount, allStreams, related,
                allStreams.isEmpty() ? (status.length() > 0 ? status : "UNPLAYABLE") : "OK",
                reason, sourceUsed.length() > 0 ? sourceUsed : "None"
        );
    }

    private VideoModels.VideoDetails raceInvidiousVideo(final String videoId) {
        List<String> invs = mirrorPool.getInvidiousMirrors();
        int n = Math.min(RACE_COUNT, invs.size());
        if (n == 0) return null;

        final CountDownLatch done = new CountDownLatch(1);
        final AtomicInteger remaining = new AtomicInteger(n);
        final AtomicReference<VideoModels.VideoDetails> progWinner = new AtomicReference<VideoModels.VideoDetails>(null);
        final AtomicReference<VideoModels.VideoDetails> anyWinner = new AtomicReference<VideoModels.VideoDetails>(null);

        for (int i = 0; i < n; i++) {
            final String mirror = invs.get(i);
            racePool.execute(new Runnable() {
                @Override
                public void run() {
                    HttpResponseData resp = null;
                    try {
                        resp = http.openStream("GET", mirror + "/api/v1/videos/" + videoId, defaultGetHeaders(), null, 5000);
                        if (resp.statusCode == 200) {
                            String body = resp.readAllUtf8(2 * 1024 * 1024);
                            VideoModels.VideoDetails d = InvidiousParser.parseVideoDetails(body, videoId, mirror, "Invidious");
                            if (!d.streams.isEmpty()) {
                                anyWinner.compareAndSet(null, d);
                                if (hasProgressiveVideo(d.streams) && progWinner.compareAndSet(null, d)) {
                                    mirrorPool.reportSuccess(mirror);
                                    done.countDown();
                                    return;
                                }
                            }
                        } else {
                            mirrorPool.reportFailure(mirror);
                        }
                    } catch (Throwable t) {
                        mirrorPool.reportFailure(mirror);
                    } finally {
                        HttpResponseData.safeClose(resp);
                        if (remaining.decrementAndGet() == 0) done.countDown();
                    }
                }
            });
        }

        try {
            done.await(5500L, TimeUnit.MILLISECONDS);
        } catch (InterruptedException ignored) {
        }
        VideoModels.VideoDetails best = progWinner.get();
        return best != null ? best : anyWinner.get();
    }

    /** Optional non-blocking fetch for related videos & full description when InnerTube/mirror omitted them. */
    public InnerTubeParser.NextDetails fetchNextDetails(String videoId) {
        try {
            JSONObject nextPayload = new JSONObject();
            nextPayload.put("context", buildWebContext());
            nextPayload.put("videoId", videoId);
            String nextJson = postInnerTube("/youtubei/v1/next?prettyPrint=false", nextPayload, UA_WEB, true, 7000);
            return InnerTubeParser.parseNextResponse(nextJson);
        } catch (Throwable ignored) {
            return null;
        }
    }

    public VideoModels.AccountProfile fetchAccountProfile() {
        if (authCookie == null || authCookie.length() == 0) return null;
        try {
            JSONObject payload = new JSONObject();
            payload.put("context", buildWebContext());
            payload.put("deviceTheme", "DEVICE_THEME_SUPPORTED");
            payload.put("userInterfaceTheme", "USER_INTERFACE_THEME_DARK");
            String json = postInnerTube("/youtubei/v1/account/account_menu?prettyPrint=false", payload, UA_WEB, true, 8000);
            return InnerTubeParser.parseAccountMenu(json);
        } catch (Throwable ignored) {
            return null;
        }
    }

    public boolean verifyAccountCookie(String cookieHeader) throws Exception {
        String saved = this.authCookie;
        try {
            this.authCookie = cookieHeader == null ? "" : cookieHeader;
            JSONObject payload = new JSONObject();
            payload.put("context", buildWebContext());
            payload.put("browseId", "FEhistory");
            String json = postInnerTube("/youtubei/v1/browse?prettyPrint=false", payload, UA_WEB, true, 10000);
            return json.contains("browseId") && !json.contains("Sign in to keep track");
        } finally {
            this.authCookie = saved;
        }
    }

    public VideoModels.FeedPage fetchSubscriptionsFeed() throws Exception {
        JSONObject payload = new JSONObject();
        payload.put("context", buildWebContext());
        payload.put("browseId", "FEsubscriptions");
        String json = postInnerTube("/youtubei/v1/browse?prettyPrint=false", payload, UA_WEB, true, 10000);
        return InnerTubeParser.parseFeedResponse(json, "Subscriptions");
    }

    private String fetchPlayerJson(String videoId, JSONObject context, String ua) throws Exception {
        JSONObject payload = new JSONObject();
        payload.put("context", context);
        payload.put("videoId", videoId);
        payload.put("contentCheckOk", true);
        payload.put("racyCheckOk", true);
        return postInnerTube("/youtubei/v1/player?prettyPrint=false", payload, ua, authCookie.length() > 0, 5000);
    }

    private String postInnerTube(String path, JSONObject payload, String ua, boolean useCookieAuth, int timeoutMs) throws Exception {
        Map<String, String> headers = new HashMap<String, String>();
        headers.put("Content-Type", "application/json");
        headers.put("User-Agent", ua);
        if (visitorData.length() > 0) {
            headers.put("X-Goog-Visitor-Id", visitorData);
        }
        if (useCookieAuth && authCookie.length() > 0) {
            AccountAuth.applyCookieAuthHeaders(headers, authCookie);
        }
        byte[] bodyBytes = payload.toString().getBytes("UTF-8");
        HttpResponseData resp = http.openStream("POST", YT_BASE + path, headers, bodyBytes, timeoutMs);
        String text = resp.readAllUtf8(6 * 1024 * 1024);
        if (resp.statusCode >= 400) {
            throw new IOException("InnerTube HTTP " + resp.statusCode + " on " + path);
        }
        return text;
    }

    private JSONObject buildWebContext() throws Exception {
        JSONObject client = new JSONObject();
        client.put("clientName", "WEB");
        client.put("clientVersion", "2.20250101.00.00");
        client.put("hl", "vi");
        client.put("gl", "VN");
        if (visitorData.length() > 0) client.put("visitorData", visitorData);
        JSONObject ctx = new JSONObject();
        ctx.put("client", client);
        return ctx;
    }

    private JSONObject buildVrContext() throws Exception {
        JSONObject client = new JSONObject();
        client.put("clientName", "ANDROID_VR");
        client.put("clientVersion", "1.61.48");
        client.put("deviceMake", "Oculus");
        client.put("deviceModel", "Quest 3");
        client.put("osName", "Android");
        client.put("osVersion", "12L");
        client.put("androidSdkVersion", 32);
        client.put("hl", "vi");
        client.put("gl", "VN");
        if (visitorData.length() > 0) client.put("visitorData", visitorData);
        JSONObject ctx = new JSONObject();
        ctx.put("client", client);
        return ctx;
    }

    private JSONObject buildIosContext() throws Exception {
        JSONObject client = new JSONObject();
        client.put("clientName", "IOS");
        client.put("clientVersion", "20.10.4");
        client.put("deviceMake", "Apple");
        client.put("deviceModel", "iPhone16,2");
        client.put("osName", "iPhone");
        client.put("osVersion", "18.3.2.22D82");
        client.put("hl", "vi");
        client.put("gl", "VN");
        if (visitorData.length() > 0) client.put("visitorData", visitorData);
        JSONObject ctx = new JSONObject();
        ctx.put("client", client);
        return ctx;
    }

    private static Map<String, String> defaultGetHeaders() {
        Map<String, String> h = new HashMap<String, String>();
        h.put("User-Agent", UA_WEB);
        return h;
    }

    private static boolean hasHlsStream(List<VideoModels.StreamOption> list) {
        for (int i = 0; i < list.size(); i++) {
            if (list.get(i).isHls) return true;
        }
        return false;
    }

    private static boolean hasProgressiveVideo(List<VideoModels.StreamOption> list) {
        for (int i = 0; i < list.size(); i++) {
            VideoModels.StreamOption s = list.get(i);
            if (!s.isAudioOnly && !s.isHls) return true;
        }
        return false;
    }
}
