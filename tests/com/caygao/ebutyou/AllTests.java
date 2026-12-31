package com.caygao.ebutyou;

import com.caygao.ebutyou.api.AccountAuth;
import com.caygao.ebutyou.api.InnerTubeParser;
import com.caygao.ebutyou.api.InvidiousParser;
import com.caygao.ebutyou.api.MediaRepository;
import com.caygao.ebutyou.api.MirrorPool;
import com.caygao.ebutyou.api.PipedParser;
import com.caygao.ebutyou.api.StreamSelector;
import com.caygao.ebutyou.api.VideoModels;
import com.caygao.ebutyou.net.BcTlsHttpClient;
import com.caygao.ebutyou.net.HttpResponseData;
import com.caygao.ebutyou.net.HttpTransport;
import com.caygao.ebutyou.net.LocalRangeProxy;
import com.caygao.ebutyou.net.PairingLoginServer;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Pure-JVM unit & integration test harness for EbutYou core modules.
 */
public final class AllTests {
    private static int passed = 0;
    private static int failed = 0;

    public static void main(String[] args) {
        run("AccountAuth cookie & Netscape parser", new Runnable() {
            @Override public void run() { testCookieAndSapisidHash(); }
        });
        run("InnerTube feed parser (videoRenderer + lockupViewModel)", new Runnable() {
            @Override public void run() { testInnerTubeFeedParser(); }
        });
        run("InnerTube player & StreamSelector (API 10 vs 19 vs Audio)", new Runnable() {
            @Override public void run() { testPlayerAndStreamSelector(); }
        });
        run("Piped parser (search & streams)", new Runnable() {
            @Override public void run() { testPipedParser(); }
        });
        run("LocalRangeProxy 200 & 206 Partial Content", new Runnable() {
            @Override public void run() { testLocalRangeProxy(); }
        });
        run("BcTlsHttpClient live TLS 1.2 handshake", new Runnable() {
            @Override public void run() { testLiveBcTlsHandshake(); }
        });
        run("InvidiousParser unit test (MP4 + M4A + proxy + related)", new Runnable() {
            @Override public void run() { testInvidiousParser(); }
        });
        run("MirrorPool notPipe.json & sticky-winner ordering", new Runnable() {
            @Override public void run() { testMirrorPool(); }
        });
        run("Live E2E resolve & Range stream for 60ItHLz5WEA (LOGIN_REQUIRED bypass)", new Runnable() {
            @Override public void run() { testLiveResolveBypassBotCheck(); }
        });
        run("PairingLoginServer 6-digit PIN auth, wrong-PIN 403 & lockout 429", new Runnable() {
            @Override public void run() { testPairingLoginServer(); }
        });
        run("Vietnamese autocomplete suggestions (suggestqueries.google.com)", new Runnable() {
            @Override public void run() { testVietnameseSuggestions(); }
        });
        run("InvidiousParser adaptive HD pairs (1080p/720p/480p) & Opus audio", new Runnable() {
            @Override public void run() { testInvidiousAdaptiveHdAndOpus(); }
        });
        run("StreamSelector HD selection & dedupeForPicker (API 31 vs 19 vs 10)", new Runnable() {
            @Override public void run() { testStreamSelectorHdAndDedupe(); }
        });
        run("Playlist ID extraction & InvidiousParser.parsePlaylist", new Runnable() {
            @Override public void run() { testPlaylistExtractAndParse(); }
        });
        run("Home content safety filter & habit-vs-first-run seed selection", new Runnable() {
            @Override public void run() { testHomeContentFilterAndHabitSeeds(); }
        });
        run("InnerTubeParser.parseAccountMenu profile extraction", new Runnable() {
            @Override public void run() { testParseAccountMenu(); }
        });
        run("VideoModels.fitAspectRatio native video aspect preservation", new Runnable() {
            @Override public void run() { testFitAspectRatio(); }
        });
        run("PairingLoginServer GET /api/pair/ping LAN probe endpoint", new Runnable() {
            @Override public void run() { testPairingPingEndpoint(); }
        });
        run("BcTlsHttpClient HTTP proxy resolution, bypass & CONNECT tunnel", new Runnable() {
            @Override public void run() { testBcTlsHttpClientWithLocalHttpProxy(); }
        });

        System.out.println("\n=== SUMMARY: " + passed + " passed, " + failed + " failed ===");
        if (failed > 0) System.exit(1);
    }

    private static void run(String name, Runnable r) {
        try {
            r.run();
            passed++;
            System.out.println("  [PASS] " + name);
        } catch (Throwable t) {
            failed++;
            System.out.println("  [FAIL] " + name + " -> " + t.getMessage());
            t.printStackTrace(System.out);
        }
    }

    private static void assertEq(Object expected, Object actual, String msg) {
        if (expected == null ? actual != null : !expected.equals(actual)) {
            throw new AssertionError(msg + " | expected=" + expected + " actual=" + actual);
        }
    }

    private static void assertTrue(boolean cond, String msg) {
        if (!cond) throw new AssertionError(msg);
    }

    private static void testCookieAndSapisidHash() {
        String netscape = "# Netscape HTTP Cookie File\n"
                + ".youtube.com\tTRUE\t/\tTRUE\t1900000000\tSAPISID\tabc123XYZ\n"
                + "#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t1900000000\tSID\tsid_val_9\n"
                + ".example.com\tTRUE\t/\tFALSE\t1900000000\tOTHER\tignore_me\n";
        String parsed = AccountAuth.parseCookieInput(netscape);
        assertTrue(parsed.contains("SAPISID=abc123XYZ"), "missing SAPISID");
        assertTrue(parsed.contains("SID=sid_val_9"), "missing HttpOnly SID");
        assertTrue(!parsed.contains("OTHER="), "should ignore non-google domain");
        assertEq("abc123XYZ", AccountAuth.extractSapisid(parsed), "extractSapisid");
        String hash = AccountAuth.buildSapisidHash("abc123XYZ", "https://www.youtube.com", 1700000000L);
        assertTrue(hash.startsWith("SAPISIDHASH 1700000000_"), "bad prefix: " + hash);
        assertEq(("SAPISIDHASH 1700000000_").length() + 40, hash.length(), "SHA-1 hex length");
        assertTrue(AccountAuth.hasValidCookie("Cookie: __Secure-3PAPISID=tok777; PREF=hl=vi"), "raw Cookie header");
    }

    private static void testInnerTubeFeedParser() {
        String sample = "{"
                + "\"responseContext\":{\"visitorData\":\"CgtVISITOR123\"},"
                + "\"contents\":{\"items\":["
                + "{\"videoRenderer\":{\"videoId\":\"dQw4w9WgXcQ\",\"title\":{\"runs\":[{\"text\":\"Test Song\"}]},"
                + "\"ownerText\":{\"runs\":[{\"text\":\"TestChannel\",\"navigationEndpoint\":{\"browseEndpoint\":{\"browseId\":\"UC123\"}}}]},"
                + "\"shortViewCountText\":{\"simpleText\":\"1M views\"},\"publishedTimeText\":{\"simpleText\":\"2 years ago\"},"
                + "\"lengthText\":{\"simpleText\":\"3:33\"},\"thumbnail\":{\"thumbnails\":[{\"url\":\"https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg\",\"width\":480}]}}},"
                + "{\"lockupViewModel\":{\"contentType\":\"LOCKUP_CONTENT_TYPE_VIDEO\",\"contentId\":\"abcdefghijk\","
                + "\"metadata\":{\"lockupMetadataViewModel\":{\"title\":{\"content\":\"Modern Card\"},"
                + "\"metadata\":{\"contentMetadataViewModel\":{\"metadataRows\":["
                + "{\"metadataParts\":[{\"text\":{\"content\":\"ModChan\"}}]},"
                + "{\"metadataParts\":[{\"text\":{\"content\":\"50K views\"}},{\"text\":{\"content\":\"1 day ago\"}}]}"
                + "]}}}}}}"
                + "]}}";
        try {
            VideoModels.FeedPage page = InnerTubeParser.parseFeedResponse(sample, "InnerTube");
            assertEq("CgtVISITOR123", page.visitorData, "visitorData");
            assertEq(2, page.items.size(), "expected 2 videos");
            assertEq("dQw4w9WgXcQ", page.items.get(0).id, "first id");
            assertEq("Test Song", page.items.get(0).title, "first title");
            assertEq("3:33", page.items.get(0).durationText, "duration");
            assertEq("abcdefghijk", page.items.get(1).id, "lockup id");
            assertEq("ModChan", page.items.get(1).channel, "lockup channel");
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    private static void testPlayerAndStreamSelector() {
        String sample = "{\"playabilityStatus\":{\"status\":\"OK\"},\"streamingData\":{"
                + "\"formats\":[{\"itag\":18,\"url\":\"https://cdn/360.mp4\",\"mimeType\":\"video/mp4; codecs=\\\"avc1.42001E\\\"\",\"qualityLabel\":\"360p\",\"height\":360,\"bitrate\":500000}],"
                + "\"adaptiveFormats\":[{\"itag\":140,\"url\":\"https://cdn/audio.m4a\",\"mimeType\":\"audio/mp4; codecs=\\\"mp4a.40.2\\\"\",\"averageBitrate\":129000}],"
                + "\"hlsManifestUrl\":\"https://cdn/master.m3u8\"}}";
        try {
            List<VideoModels.StreamOption> streams = InnerTubeParser.parsePlayerStreams(sample, "UA", "InnerTube-VR");
            assertEq(3, streams.size(), "expected 3 streams");

            VideoModels.StreamOption api10 = StreamSelector.selectBest(streams, 10, StreamSelector.PREF_AUTO, false);
            assertEq(18, api10.itag, "API 10 must choose itag 18 MP4");

            VideoModels.StreamOption api19Hd = StreamSelector.selectBest(streams, 19, StreamSelector.PREF_720P, false);
            assertTrue(api19Hd.isHls, "API 19 720p must fall back to HLS");

            VideoModels.StreamOption audio = StreamSelector.selectBest(streams, 10, StreamSelector.PREF_AUTO, true);
            assertEq(140, audio.itag, "Audio-only must pick itag 140 M4A");
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    private static void testPipedParser() {
        String sample = "{\"title\":\"Piped Vid\",\"uploader\":\"PChan\",\"views\":12500,\"duration\":185,"
                + "\"videoStreams\":[{\"url\":\"https://p/v360.mp4\",\"mimeType\":\"video/mp4\",\"quality\":\"360p\",\"videoOnly\":false}],"
                + "\"audioStreams\":[{\"url\":\"https://p/a.m4a\",\"mimeType\":\"audio/mp4\",\"bitrate\":128000}],"
                + "\"relatedStreams\":[]}";
        try {
            VideoModels.VideoDetails d = PipedParser.parsePipedStreams(sample, "dQw4w9WgXcQ", "Piped");
            assertEq("OK", d.playabilityStatus, "status OK");
            assertEq(2, d.streams.size(), "video + audio");
            assertEq("3:05", d.video.durationText, "duration");
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    private static void testLocalRangeProxy() {
        final byte[] fakePayload = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ".getBytes();
        HttpTransport fakeTransport = new HttpTransport() {
            @Override
            public HttpResponseData openStream(String method, String url, Map<String, String> headers, byte[] body, int timeoutMs) {
                String range = headers != null ? headers.get("Range") : null;
                Map<String, String> respHdr = new HashMap<String, String>();
                respHdr.put("content-type", "video/mp4");
                if (range != null && range.startsWith("bytes=10-19")) {
                    byte[] slice = Arrays.copyOfRange(fakePayload, 10, 20);
                    respHdr.put("content-range", "bytes 10-19/" + fakePayload.length);
                    respHdr.put("content-length", String.valueOf(slice.length));
                    return new HttpResponseData(206, "Partial Content", respHdr, new ByteArrayInputStream(slice), url, null);
                }
                respHdr.put("content-length", String.valueOf(fakePayload.length));
                return new HttpResponseData(200, "OK", respHdr, new ByteArrayInputStream(fakePayload), url, null);
            }
        };
        LocalRangeProxy proxy = new LocalRangeProxy(fakeTransport);
        try {
            String localUrl = proxy.registerStream("https://example/video.mp4", null, "video/mp4", false);
            HttpURLConnection c1 = (HttpURLConnection) new URL(localUrl).openConnection();
            assertEq(200, c1.getResponseCode(), "full GET 200");
            byte[] b1 = new HttpResponseData(200, "OK", null, c1.getInputStream(), localUrl, null).readAllBytes(1024);
            assertEq(fakePayload.length, b1.length, "full length");

            HttpURLConnection c2 = (HttpURLConnection) new URL(localUrl).openConnection();
            c2.setRequestProperty("Range", "bytes=10-19");
            assertEq(206, c2.getResponseCode(), "range GET 206");
            byte[] b2 = new HttpResponseData(206, "Partial Content", null, c2.getInputStream(), localUrl, null).readAllBytes(1024);
            assertEq("ABCDEFGHIJ", new String(b2, "UTF-8"), "range slice");
        } catch (IOException e) {
            throw new RuntimeException(e);
        } finally {
            proxy.close();
        }
    }

    private static void testLiveBcTlsHandshake() {
        BcTlsHttpClient client = new BcTlsHttpClient();
        HttpResponseData resp = null;
        try {
            Map<String, String> headers = new HashMap<String, String>();
            headers.put("Content-Type", "application/json");
            byte[] body = ("{\"context\":{\"client\":{\"clientName\":\"WEB\",\"clientVersion\":\"2.20250101.00.00\",\"hl\":\"vi\",\"gl\":\"VN\"}},\"query\":\"lofi\"}").getBytes("UTF-8");
            resp = client.openStream("POST", "https://www.youtube.com/youtubei/v1/search?prettyPrint=false", headers, body, 15000);
            assertEq(200, resp.statusCode, "InnerTube search via pure-Java BcTlsHttpClient");
            String text = resp.readAllUtf8(5 * 1024 * 1024);
            VideoModels.FeedPage page = InnerTubeParser.parseFeedResponse(text, "BcTls");
            assertTrue(page.items.size() >= 3, "expected >= 3 live videos via bctls, got " + page.items.size());
        } catch (Exception e) {
            throw new RuntimeException("BcTls live test failed: " + e.getMessage(), e);
        } finally {
            HttpResponseData.safeClose(resp);
        }
    }

    private static void testInvidiousParser() {
        String sample = "{\"videoId\":\"60ItHLz5WEA\",\"title\":\"Alan Walker - Faded\",\"author\":\"Alan Walker\","
                + "\"authorId\":\"UCJrOtniJ0-NWz37R30urifQ\",\"authorThumbnails\":[{\"url\":\"https://yt3.ggpht.com/av100\",\"width\":100}],"
                + "\"viewCount\":3700000000,\"lengthSeconds\":213,"
                + "\"description\":\"Official MV\",\"subCountText\":\"45M subscribers\","
                + "\"videoThumbnails\":[{\"url\":\"https://i.ytimg.com/vi/60ItHLz5WEA/mqdefault.jpg\",\"width\":320}],"
                + "\"formatStreams\":[{\"url\":\"https://rr1.googlevideo.com/v18\",\"itag\":\"18\",\"type\":\"video/mp4; codecs=\\\"avc1.42001E\\\"\",\"qualityLabel\":\"360p\",\"bitrate\":\"500000\"}],"
                + "\"adaptiveFormats\":[{\"url\":\"https://rr1.googlevideo.com/a140\",\"itag\":\"140\",\"type\":\"audio/mp4; codecs=\\\"mp4a.40.2\\\"\",\"bitrate\":\"128000\"}],"
                + "\"recommendedVideos\":[{\"type\":\"video\",\"videoId\":\"abcdefghijk\",\"title\":\"Next Song\",\"author\":\"Other\",\"authorThumbnails\":[{\"url\":\"https://yt3.ggpht.com/av100\",\"width\":100}],\"lengthSeconds\":180,\"viewCountText\":\"10K views\"}]}";
        try {
            VideoModels.VideoDetails d = InvidiousParser.parseVideoDetails(sample, "60ItHLz5WEA", "http://you.dwyu.tw/", "Invidious");
            assertEq("OK", d.playabilityStatus, "invidious OK");
            assertEq("3:33", d.video.durationText, "duration");
            assertEq("https://yt3.ggpht.com/av100", d.video.channelAvatarUrl, "video channel avatar");
            assertEq(4, d.streams.size(), "direct+proxy for MP4 and M4A");
            assertEq("Invidious", d.streams.get(0).source, "first direct MP4");
            assertTrue(d.streams.get(1).url.equals("http://you.dwyu.tw/latest_version?id=60ItHLz5WEA&itag=18&local=true"), "proxy fallback MP4 URL");
            assertTrue(d.streams.get(2).isAudioOnly && d.streams.get(3).isAudioOnly, "audio streams");
            assertEq(1, d.relatedVideos.size(), "related videos parsed");
            assertEq("https://yt3.ggpht.com/av100", d.relatedVideos.get(0).channelAvatarUrl, "related channel avatar");
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    private static void testMirrorPool() {
        MirrorPool pool = new MirrorPool();
        int before = pool.getInvidiousMirrors().size();
        assertTrue(before >= 4, "seeded mirrors >= 4");
        int added = pool.parseDirectoryJson("{\"invidious\":[\"http://you.dwyu.tw/\",\"http://new-mirror.example:3000\"],\"piped\":[\"https://piped2.example\"]}");
        assertEq(2, added, "should add 1 new invidious + 1 new piped");
        pool.reportSuccess("http://new-mirror.example:3000");
        assertEq("http://new-mirror.example:3000", pool.getInvidiousMirrors().get(0), "sticky winner promoted to front");
        pool.reportFailure("http://new-mirror.example:3000");
        List<String> after = pool.getInvidiousMirrors();
        assertEq("http://new-mirror.example:3000", after.get(after.size() - 1), "failed mirror pushed to back");
    }

    private static void testLiveResolveBypassBotCheck() {
        BcTlsHttpClient client = new BcTlsHttpClient();
        MediaRepository repo = new MediaRepository(client);
        LocalRangeProxy proxy = new LocalRangeProxy(client);
        try {
            VideoModels.VideoItem seed = new VideoModels.VideoItem(
                    "60ItHLz5WEA", "Alan Walker - Faded", "Alan Walker", "", "", "", "", "", "", false);
            VideoModels.VideoDetails details = repo.resolveVideoDetails(seed);
            assertEq("OK", details.playabilityStatus, "60ItHLz5WEA must resolve OK (got " + details.playabilityStatus + " / " + details.playabilityReason + ")");
            assertTrue(!details.streams.isEmpty(), "must have playable streams");
            VideoModels.StreamOption best = StreamSelector.selectBest(details.streams, 10, StreamSelector.PREF_AUTO, false);
            assertTrue(best != null, "StreamSelector must pick a stream for API 10");
            String localUrl = proxy.registerStream(best.url, null, best.mimeType, best.isHls);
            HttpURLConnection conn = (HttpURLConnection) new URL(localUrl).openConnection();
            conn.setRequestProperty("Range", "bytes=0-4095");
            int code = conn.getResponseCode();
            assertEq(206, code, "Range stream through LocalRangeProxy must be HTTP 206 (src=" + best.source + ")");
            byte[] buf = new HttpResponseData(code, "Partial Content", null, conn.getInputStream(), localUrl, null).readAllBytes(8192);
            assertTrue(buf.length >= 16, "must receive MP4 header bytes");
            assertTrue(new String(buf, 4, 4, "ISO-8859-1").equals("ftyp"), "stream must start with MP4 ftyp box");
            System.out.println("      -> Resolved via " + details.sourceUsed + " | stream=" + best.displayLabel() + " (" + best.source + ") | HTTP 206 ftyp OK");
        } catch (Exception e) {
            throw new RuntimeException("Live 60ItHLz5WEA E2E failed: " + e.getMessage(), e);
        } finally {
            proxy.close();
        }
    }

    private static void testPairingLoginServer() {
        final String[] received = new String[]{""};
        PairingLoginServer srv = new PairingLoginServer(new PairingLoginServer.PairingCallback() {
            @Override public void onCookieReceived(String normalizedCookie) { received[0] = normalizedCookie; }
            @Override public void onError(String message) {}
        }, 0, 0);
        try {
            srv.start();
            int port = srv.getPort();
            String pin = srv.getPin();
            assertEq(6, pin.length(), "PIN must be 6 digits");

            // 1. GET / serves pairing HTML page
            HttpURLConnection g = (HttpURLConnection) new URL("http://127.0.0.1:" + port + "/").openConnection();
            assertEq(200, g.getResponseCode(), "GET / 200");
            String html = new HttpResponseData(200, "OK", null, g.getInputStream(), "", null).readAllUtf8(65536);
            assertTrue(html.contains("EbutYou"), "HTML mentions EbutYou");

            // 2. Wrong PIN -> 403
            String wrongBody = "{\"pin\":\"000000\",\"cookie\":\"SAPISID=abc\"}";
            if ("000000".equals(pin)) wrongBody = "{\"pin\":\"111111\",\"cookie\":\"SAPISID=abc\"}";
            assertEq(403, postPair(port, wrongBody), "wrong PIN must return 403");

            // 3. Valid PIN + valid cookie -> 200 and callback fires
            String okBody = "{\"pin\":\"" + pin.substring(0, 3) + " " + pin.substring(3, 6) + "\",\"cookie\":\"SAPISID=tok999; SID=s1\"}";
            assertEq(200, postPair(port, okBody), "valid PIN + cookie returns 200");
            assertTrue(received[0].contains("SAPISID=tok999"), "callback received cookie");
        } catch (Exception e) {
            throw new RuntimeException(e);
        } finally {
            srv.close();
        }

        // 4. Lockout after 5 wrong attempts -> 429
        PairingLoginServer srv2 = new PairingLoginServer(null, 0, 0);
        try {
            srv2.start();
            int port2 = srv2.getPort();
            String badPin = "000000".equals(srv2.getPin()) ? "999999" : "000000";
            String badBody = "{\"pin\":\"" + badPin + "\",\"cookie\":\"SAPISID=x\"}";
            for (int i = 0; i < 4; i++) {
                assertEq(403, postPair(port2, badBody), "attempt " + (i + 1) + " returns 403");
            }
            assertEq(429, postPair(port2, badBody), "5th wrong attempt triggers 429 lockout");
        } catch (Exception e) {
            throw new RuntimeException(e);
        } finally {
            srv2.close();
        }
    }

    private static void testVietnameseSuggestions() {
        MediaRepository repo = new MediaRepository(new BcTlsHttpClient());
        List<String> list = repo.fetchSuggestions("sơn tùng");
        assertTrue(list.size() >= 3, "expected >= 3 Vietnamese suggestions, got " + list.size());
        System.out.println("      -> Suggestions: " + list.subList(0, Math.min(3, list.size())));
    }

    private static void testInvidiousAdaptiveHdAndOpus() {
        String sample = "{"
                + "\"videoId\":\"nfWlot6h_JM\",\"title\":\"Shake It Off\",\"author\":\"Taylor Swift\","
                + "\"formatStreams\":[{\"itag\":\"18\",\"url\":\"https://gv/360\",\"type\":\"video/mp4; codecs=\\\"avc1.42001E, mp4a.40.2\\\"\",\"qualityLabel\":\"360p\",\"bitrate\":\"500000\"}],"
                + "\"adaptiveFormats\":["
                + "  {\"itag\":\"140\",\"url\":\"https://gv/m4a\",\"type\":\"audio/mp4; codecs=\\\"mp4a.40.2\\\"\",\"bitrate\":\"130517\"},"
                + "  {\"itag\":\"251\",\"url\":\"https://gv/opus\",\"type\":\"audio/webm; codecs=\\\"opus\\\"\",\"bitrate\":\"135800\"},"
                + "  {\"itag\":\"135\",\"url\":\"https://gv/480\",\"type\":\"video/mp4; codecs=\\\"avc1.4D401E\\\"\",\"qualityLabel\":\"480p\",\"bitrate\":\"983632\"},"
                + "  {\"itag\":\"136\",\"url\":\"https://gv/720\",\"type\":\"video/mp4; codecs=\\\"avc1.4D401F\\\"\",\"qualityLabel\":\"720p\",\"bitrate\":\"1407172\"},"
                + "  {\"itag\":\"137\",\"url\":\"https://gv/1080\",\"type\":\"video/mp4; codecs=\\\"avc1.640028\\\"\",\"qualityLabel\":\"1080p\",\"bitrate\":\"4334716\"},"
                + "  {\"itag\":\"399\",\"url\":\"https://gv/av1\",\"type\":\"video/mp4; codecs=\\\"av01.0.08M.08\\\"\",\"qualityLabel\":\"1080p\",\"bitrate\":\"2287656\"}"
                + "]}";
        try {
            VideoModels.VideoDetails d = InvidiousParser.parseVideoDetails(sample, "nfWlot6h_JM", "http://you.dwyu.tw/", "Invidious");
            boolean has1080 = false, has720 = false, has480 = false, hasOpus = false, hasM4a = false;
            for (int i = 0; i < d.streams.size(); i++) {
                VideoModels.StreamOption s = d.streams.get(i);
                if (s.isAdaptivePair() && s.height == 1080) {
                    has1080 = true;
                    assertEq(140, s.audioItag, "1080p paired with M4A 140");
                    assertEq(137, s.itag, "must pick avc1 137 not av01 399");
                }
                if (s.isAdaptivePair() && s.height == 720) has720 = true;
                if (s.isAdaptivePair() && s.height == 480) has480 = true;
                if (s.isAudioOnly && s.itag == 251) hasOpus = true;
                if (s.isAudioOnly && s.itag == 140) hasM4a = true;
            }
            assertTrue(has1080 && has720 && has480, "must emit 1080p, 720p, and 480p adaptive pairs");
            assertTrue(hasOpus && hasM4a, "must emit both Opus 251 and M4A 140 audio");
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    private static void testStreamSelectorHdAndDedupe() {
        List<VideoModels.StreamOption> list = Arrays.asList(
                new VideoModels.StreamOption("https://d/360", "video/mp4", "360p", 18, 500000, 360, false, false, "", "Invidious"),
                new VideoModels.StreamOption("https://p/360", "video/mp4", "360p", 18, 500000, 360, false, false, "", "Invidious-Proxy"),
                new VideoModels.StreamOption("https://d/720", "video/mp4", "720p", 136, 1400000, 720, false, false, "", "Invidious", "https://d/m4a", "audio/mp4", 140),
                new VideoModels.StreamOption("https://p/720", "video/mp4", "720p", 136, 1400000, 720, false, false, "", "Invidious-Proxy", "https://p/m4a", "audio/mp4", 140),
                new VideoModels.StreamOption("https://d/1080", "video/mp4", "1080p", 137, 4300000, 1080, false, false, "", "Invidious", "https://d/m4a", "audio/mp4", 140),
                new VideoModels.StreamOption("https://d/m4a", "audio/mp4", "Audio M4A", 140, 130000, 0, true, false, "", "Invidious"),
                new VideoModels.StreamOption("https://d/opus", "audio/webm", "Audio Opus", 251, 136000, 0, true, false, "", "Invidious")
        );

        VideoModels.StreamOption s31Auto = StreamSelector.selectBest(list, 31, StreamSelector.PREF_AUTO, false);
        assertEq(360, s31Auto.height, "API 31 auto prefers reliable progressive 360p when available");
        VideoModels.StreamOption s31Hd720 = StreamSelector.selectBest(list, 31, StreamSelector.PREF_720P, false);
        assertEq(720, s31Hd720.height, "API 31 explicit 720p chooses 720p adaptive HD");
        VideoModels.StreamOption s10Auto = StreamSelector.selectBest(list, 10, StreamSelector.PREF_AUTO, false);
        assertEq(360, s10Auto.height, "API 10 auto must choose 360p progressive");
        VideoModels.StreamOption s1080 = StreamSelector.selectBest(list, 31, StreamSelector.PREF_1080P, false);
        assertEq(1080, s1080.height, "explicit 1080p must choose 1080p adaptive HD");
        VideoModels.StreamOption sAudio31 = StreamSelector.selectBest(list, 31, StreamSelector.PREF_AUDIO, true);
        assertEq(140, sAudio31.itag, "API 31 audio prefers reliable M4A 140 first");
        VideoModels.StreamOption sAudio19 = StreamSelector.selectBest(list, 19, StreamSelector.PREF_AUDIO, true);
        assertEq(140, sAudio19.itag, "API 19 audio picks M4A 140");

        List<VideoModels.StreamOption> d31 = StreamSelector.dedupeForPicker(list, 31, true);
        assertEq(5, d31.size(), "API 31 deduped picker has 1080p, 720p, 360p, Opus, M4A");
        assertEq(1080, d31.get(0).height, "picker sorted desc by height");
        assertTrue(d31.get(1).source.contains("-Proxy"), "preferProxy keeps proxy entry");

        List<VideoModels.StreamOption> d19 = StreamSelector.dedupeForPicker(list, 19, false);
        assertEq(4, d19.size(), "API 19 picker hides Opus");
    }

    private static void testPlaylistExtractAndParse() {
        try {
            assertEq("PL1234567890ABCDEF",
                    InvidiousParser.extractPlaylistId("https://www.youtube.com/playlist?list=PL1234567890ABCDEF"),
                    "playlist url");
            assertEq("OLAK5uy_abc123456",
                    InvidiousParser.extractPlaylistId("https://youtu.be/60ItHLz5WEA?list=OLAK5uy_abc123456"),
                    "watch list url");
            assertEq("PL_ABCDEF1234567",
                    InvidiousParser.extractPlaylistId("PL_ABCDEF1234567"),
                    "raw playlist id");
            assertEq(null, InvidiousParser.extractPlaylistId("nhạc việt"), "plain query");

            String plJson = "{\"playlistId\":\"PL1234567890\",\"title\":\"Tay Du Ky 1986\",\"author\":\"CCTV\","
                    + "\"videos\":[{\"type\":\"video\",\"videoId\":\"60ItHLz5WEA\",\"title\":\"Tap 1\",\"author\":\"CCTV\",\"lengthSeconds\":2700}]}";
            VideoModels.PlaylistPage pl = InvidiousParser.parsePlaylist(plJson, "PL1234567890", "Invidious");
            assertEq("Tay Du Ky 1986", pl.title, "playlist title");
            assertEq(1, pl.items.size(), "playlist count");
            assertEq("45:00", pl.items.get(0).durationText, "episode duration");
        } catch (Throwable t) {
            throw new RuntimeException(t);
        }
    }

    private static void testHomeContentFilterAndHabitSeeds() {
        VideoModels.VideoItem edu = new VideoModels.VideoItem("aaa11111111", "Khoa học vũ trụ thú vị", "EduVN", "", "", "", "12:00", "", "", false);
        VideoModels.VideoItem anime = new VideoModels.VideoItem("bbb22222222", "Hoạt hình Doraemon tập mới", "POPS Kids", "", "", "", "20:00", "", "", false);
        VideoModels.VideoItem horror = new VideoModels.VideoItem("ccc33333333", "Truyện kinh dị ma ám", "HorrorTV", "", "", "", "15:00", "", "", false);
        VideoModels.VideoItem gang = new VideoModels.VideoItem("ddd44444444", "Giang hồ đánh nhau", "Drama", "", "", "", "08:00", "", "", false);
        VideoModels.VideoItem live = new VideoModels.VideoItem("eee55555555", "Livestream nhạc chill", "DJ", "", "", "", "LIVE", "", "", true);
        VideoModels.VideoItem noDur = new VideoModels.VideoItem("fff66666666", "Video không thời lượng", "X", "", "", "", "", "", "", false);

        assertTrue(MediaRepository.isCleanHomeVideo(edu), "education video allowed");
        assertTrue(MediaRepository.isCleanHomeVideo(anime), "animation video allowed");
        assertTrue(!MediaRepository.isCleanHomeVideo(horror), "horror blocked");
        assertTrue(!MediaRepository.isCleanHomeVideo(gang), "violence blocked");
        assertTrue(!MediaRepository.isCleanHomeVideo(live), "livestream blocked");
        assertTrue(!MediaRepository.isCleanHomeVideo(noDur), "empty duration blocked");

        int[] invPage = new int[]{0};
        List<String> firstRun1 = MediaRepository.selectHomeQueries(null, 1, invPage);
        assertEq(3, firstRun1.size(), "first run returns 3 queries");
        assertEq(1, invPage[0], "first run invPage 1");
        assertTrue(firstRun1.get(0).contains("khoa học"), "edu seed");
        assertTrue(firstRun1.get(1).contains("hoạt hình"), "animation seed");
        assertTrue(firstRun1.get(2).contains("nhạc"), "music seed");

        List<String> firstRun2 = MediaRepository.selectHomeQueries(null, 2, invPage);
        assertTrue(!firstRun1.equals(firstRun2), "page 2 rotates queries");

        MediaRepository.selectHomeQueries(null, 6, invPage);
        assertEq(2, invPage[0], "page 6 advances Invidious page 2");

        List<String> habits = Arrays.asList("rust programming", "piano cover");
        List<String> h1 = MediaRepository.selectHomeQueries(habits, 1, invPage);
        assertEq("rust programming", h1.get(0), "habit seed prioritized");
    }

    private static void testParseAccountMenu() {
        String sample = "{\"actions\":[{\"openPopupAction\":{\"popup\":{\"multiPageMenuRenderer\":{\"header\":{\"activeAccountHeaderRenderer\":{\"accountName\":{\"simpleText\":\"Nguyễn Kiên\"},\"channelHandle\":{\"runs\":[{\"text\":\"@nguyenkien\"}]},\"email\":{\"simpleText\":\"kien@example.com\"},\"accountPhoto\":{\"thumbnails\":[{\"url\":\"//yt3.ggpht.com/s48/photo.jpg\"},{\"url\":\"//yt3.ggpht.com/s88/photo.jpg\"}]}}}}}}}]}";
        VideoModels.AccountProfile p = InnerTubeParser.parseAccountMenu(sample);
        assertTrue(p != null, "profile parsed");
        assertEq("Nguyễn Kiên", p.name, "account name");
        assertEq("@nguyenkien", p.handle, "account handle");
        assertEq("kien@example.com", p.email, "account email");
        assertEq("https://yt3.ggpht.com/s88/photo.jpg", p.avatarUrl, "account avatar");
    }

    private static void testFitAspectRatio() {
        int[] f1 = VideoModels.fitAspectRatio(2400, 1080, 1920, 1080);
        assertEq(1920, f1[0], "16:9 inside 20:9 width");
        assertEq(1080, f1[1], "16:9 inside 20:9 height");

        int[] f2 = VideoModels.fitAspectRatio(1920, 1080, 640, 480);
        assertEq(1440, f2[0], "4:3 inside 16:9 width");
        assertEq(1080, f2[1], "4:3 inside 16:9 height");

        int[] f3 = VideoModels.fitAspectRatio(1920, 1080, 1080, 1920);
        assertEq(608, f3[0], "9:16 inside 16:9 width");
        assertEq(1080, f3[1], "9:16 inside 16:9 height");

        int[] f4 = VideoModels.fitAspectRatio(1920, 1080, 2560, 1080);
        assertEq(1920, f4[0], "21:9 inside 16:9 width");
        assertEq(810, f4[1], "21:9 inside 16:9 height");
    }

    private static void testPairingPingEndpoint() {
        PairingLoginServer srv = new PairingLoginServer(null, 0, 0);
        try {
            srv.start();
            int port = srv.getPort();
            HttpURLConnection c = (HttpURLConnection) new URL("http://127.0.0.1:" + port + "/api/pair/ping").openConnection();
            assertEq(200, c.getResponseCode(), "ping returns 200");
            String body = new HttpResponseData(200, "OK", null, c.getInputStream(), "", null).readAllUtf8(4096);
            assertTrue(body.contains("EbutYouPair"), "ping identifies EbutYouPair");
            assertTrue(body.contains(String.valueOf(port)), "ping includes port");
        } catch (Exception e) {
            throw new RuntimeException(e);
        } finally {
            srv.close();
        }
    }

    private static void testBcTlsHttpClientWithLocalHttpProxy() {
        String oldHost = System.getProperty("http.proxyHost");
        String oldPort = System.getProperty("http.proxyPort");
        String oldNon = System.getProperty("http.nonProxyHosts");
        String oldHttpsHost = System.getProperty("https.proxyHost");
        String oldHttpsPort = System.getProperty("https.proxyPort");
        java.net.ServerSocket proxySrv = null;
        try {
            proxySrv = new java.net.ServerSocket(0, 8, java.net.InetAddress.getByName("127.0.0.1"));
            final int proxyPort = proxySrv.getLocalPort();
            final java.util.concurrent.atomic.AtomicReference<String> seenLine1 =
                    new java.util.concurrent.atomic.AtomicReference<String>("");
            final java.util.concurrent.atomic.AtomicReference<String> seenLine2 =
                    new java.util.concurrent.atomic.AtomicReference<String>("");

            final java.net.ServerSocket srvRef = proxySrv;
            Thread t = new Thread(new Runnable() {
                @Override public void run() {
                    try {
                        for (int i = 0; i < 2; i++) {
                            java.net.Socket s = srvRef.accept();
                            try {
                                java.io.BufferedReader br = new java.io.BufferedReader(
                                        new java.io.InputStreamReader(s.getInputStream(), "ISO-8859-1"));
                                String line = br.readLine();
                                if (i == 0) {
                                    seenLine1.set(line == null ? "" : line);
                                    while ((line = br.readLine()) != null && line.length() > 0) {}
                                    byte[] body = "proxy-ok".getBytes("UTF-8");
                                    String resp = "HTTP/1.1 200 OK\r\nContent-Length: " + body.length + "\r\nConnection: close\r\n\r\n";
                                    s.getOutputStream().write(resp.getBytes("ISO-8859-1"));
                                    s.getOutputStream().write(body);
                                    s.getOutputStream().flush();
                                } else {
                                    seenLine2.set(line == null ? "" : line);
                                    while ((line = br.readLine()) != null && line.length() > 0) {}
                                    s.getOutputStream().write("HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n".getBytes("ISO-8859-1"));
                                    s.getOutputStream().flush();
                                }
                            } finally {
                                s.close();
                            }
                        }
                    } catch (Throwable ignored) {}
                }
            }, "mock-proxy-test");
            t.setDaemon(true);
            t.start();

            System.clearProperty("https.proxyHost");
            System.clearProperty("https.proxyPort");
            System.setProperty("http.proxyHost", "127.0.0.1");
            System.setProperty("http.proxyPort", String.valueOf(proxyPort));
            System.setProperty("http.nonProxyHosts", "skip.local|*.internal");

            // 1. Loopback bypass
            assertEq(null, BcTlsHttpClient.resolveHttpProxy(java.net.URI.create("http://127.0.0.1:8080/a"), false), "loopback bypass");
            assertEq(null, BcTlsHttpClient.resolveHttpProxy(java.net.URI.create("https://localhost/a"), true), "localhost bypass");
            // 2. nonProxyHosts bypass
            assertEq(null, BcTlsHttpClient.resolveHttpProxy(java.net.URI.create("http://skip.local/a"), false), "exact nonProxyHosts");
            assertEq(null, BcTlsHttpClient.resolveHttpProxy(java.net.URI.create("https://db.internal/a"), true), "wildcard nonProxyHosts");

            BcTlsHttpClient client = new BcTlsHttpClient();
            // 3. Plain HTTP routes through proxy with absolute URI
            HttpResponseData r1 = client.openStream("GET", "http://example.test/ping", null, null, 4000);
            try {
                assertEq(200, r1.statusCode, "http via proxy 200");
                assertEq("proxy-ok", r1.readAllUtf8(1024), "http via proxy body");
            } finally {
                r1.close();
            }
            assertEq("GET http://example.test/ping HTTP/1.1", seenLine1.get(), "absolute URI sent to HTTP proxy");

            // 4. HTTPS sends CONNECT tunnel and fails cleanly on non-200
            boolean failed = false;
            try {
                client.openStream("GET", "https://example.test/secure", null, null, 4000);
            } catch (IOException expected) {
                failed = expected.getMessage() != null && expected.getMessage().contains("502");
            }
            assertTrue(failed, "HTTPS CONNECT 502 raises clear IOException");
            assertEq("CONNECT example.test:443 HTTP/1.1", seenLine2.get(), "CONNECT request sent to proxy");
            t.join(2000);
        } catch (Exception e) {
            throw new RuntimeException(e);
        } finally {
            if (proxySrv != null) try { proxySrv.close(); } catch (Throwable ignored) {}
            restoreProp("http.proxyHost", oldHost);
            restoreProp("http.proxyPort", oldPort);
            restoreProp("http.nonProxyHosts", oldNon);
            restoreProp("https.proxyHost", oldHttpsHost);
            restoreProp("https.proxyPort", oldHttpsPort);
        }
    }

    private static void restoreProp(String k, String v) {
        if (v == null) System.clearProperty(k); else System.setProperty(k, v);
    }

    private static int postPair(int port, String jsonBody) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL("http://127.0.0.1:" + port + "/api/pair").openConnection();
        c.setRequestMethod("POST");
        c.setDoOutput(true);
        c.setRequestProperty("Content-Type", "application/json");
        byte[] bytes = jsonBody.getBytes("UTF-8");
        c.getOutputStream().write(bytes);
        c.getOutputStream().flush();
        return c.getResponseCode();
    }
}
