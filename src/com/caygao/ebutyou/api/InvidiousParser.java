package com.caygao.ebutyou.api;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Pure-Java parser for Invidious REST API (/api/v1/videos, /api/v1/search, /api/v1/trending).
 * Zero android.* imports — 100% JVM unit-testable.
 */
public final class InvidiousParser {
    private static final String DEFAULT_UA =
            "Mozilla/5.0 (Linux; Android 10) AppleWebKit/537.36 (KHTML, like Gecko) Mobile Safari/537.36";

    private InvidiousParser() {}

    public static String extractPlaylistId(String input) {
        if (input == null) return null;
        String s = input.trim();
        if (s.length() == 0) return null;
        int pos = s.indexOf("list=");
        if (pos >= 0) {
            StringBuilder sb = new StringBuilder();
            for (int i = pos + 5; i < s.length(); i++) {
                char c = s.charAt(i);
                if (isIdChar(c)) sb.append(c);
                else break;
            }
            if (sb.length() >= 10) return sb.toString();
        }
        if ((s.startsWith("PL") || s.startsWith("OLAK") || s.startsWith("UU") || s.startsWith("RD"))
                && s.length() >= 12) {
            for (int i = 0; i < s.length(); i++) {
                if (!isIdChar(s.charAt(i))) return null;
            }
            return s;
        }
        return null;
    }

    private static boolean isIdChar(char c) {
        return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z')
                || (c >= '0' && c <= '9') || c == '_' || c == '-';
    }

    public static VideoModels.PlaylistPage parsePlaylist(String jsonStr, String listId, String sourceLabel) throws Exception {
        JSONObject j = new JSONObject(jsonStr);
        String id = j.optString("playlistId", listId);
        if (id.length() == 0) id = listId == null ? "" : listId;
        String title = j.optString("title", id);
        String author = j.optString("author", "");
        JSONArray arr = j.optJSONArray("videos");
        List<VideoModels.VideoItem> items = parseVideoArray(arr);
        return new VideoModels.PlaylistPage(id, title, author, items, sourceLabel);
    }

    public static VideoModels.VideoDetails parseVideoDetails(
            String jsonStr,
            String videoId,
            String mirrorBase,
            String sourceLabel) throws Exception {
        JSONObject j = new JSONObject(jsonStr);
        String id = j.optString("videoId", videoId);
        if (id.length() == 0) id = videoId;
        String base = trimSlash(mirrorBase);

        String title = j.optString("title", "");
        String author = j.optString("author", "");
        String authorId = j.optString("authorId", "");
        long views = j.optLong("viewCount", 0L);
        String viewsText = views > 0 ? InnerTubeParser.formatViews(String.valueOf(views)) : "";
        String pub = j.optString("publishedText", "");
        int lenSec = j.optInt("lengthSeconds", 0);
        boolean isLive = j.optBoolean("liveNow", false);
        String dur = isLive ? "LIVE" : InnerTubeParser.formatDuration(lenSec);
        String thumb = pickBestThumb(j.optJSONArray("videoThumbnails"), id);
        String avatar = pickAvatarThumb(j.optJSONArray("authorThumbnails"));
        String desc = j.optString("description", "");
        String subCount = j.optString("subCountText", "");

        VideoModels.VideoItem video = new VideoModels.VideoItem(
                id, title, author, authorId, viewsText, pub, dur, thumb, avatar, isLive);

        List<VideoModels.StreamOption> streams = new ArrayList<VideoModels.StreamOption>();

        // 1) Progressive MP4 streams (formatStreams) — emit direct URL + local=true mirror fallback
        boolean hasProgressive = false;
        JSONArray fs = j.optJSONArray("formatStreams");
        if (fs != null) {
            for (int i = 0; i < fs.length(); i++) {
                JSONObject f = fs.optJSONObject(i);
                if (f == null) continue;
                String url = f.optString("url", "");
                int itag = parseItag(f.optString("itag", "0"));
                String type = f.optString("type", "video/mp4");
                String mime = stripMimeParams(type);
                String qLabel = f.optString("qualityLabel", f.optString("resolution", "360p"));
                int height = parseHeight(qLabel);
                if (height == 0 && itag == 18) height = 360;
                int bitrate = parseBitrate(f.optString("bitrate", "0"));
                if (url.length() > 0) {
                    streams.add(new VideoModels.StreamOption(
                            url, mime, qLabel, itag, bitrate, height, false, false, DEFAULT_UA, sourceLabel));
                    hasProgressive = true;
                }
                if (base.length() > 0 && itag > 0) {
                    String proxUrl = base + "/latest_version?id=" + id + "&itag=" + itag + "&local=true";
                    streams.add(new VideoModels.StreamOption(
                            proxUrl, mime, qLabel, itag, bitrate, height, false, false, DEFAULT_UA, sourceLabel + "-Proxy"));
                    hasProgressive = true;
                }
            }
        }

        // 2) Adaptive Formats — Pass A: ALL Audio (M4A + Opus WebM) & pick best companion M4A
        JSONArray af = j.optJSONArray("adaptiveFormats");
        String bestAudioDirectUrl = "";
        String bestAudioProxyUrl = "";
        int bestAudioItag = 0;
        int bestAudioBitrate = -1;
        if (af != null) {
            for (int i = 0; i < af.length(); i++) {
                JSONObject f = af.optJSONObject(i);
                if (f == null) continue;
                String type = f.optString("type", "");
                String lowType = type.toLowerCase(Locale.US);
                boolean isM4a = lowType.contains("audio/mp4");
                boolean isWebmOpus = lowType.contains("audio/webm") && (lowType.contains("opus") || !lowType.contains("vorbis"));
                if (!isM4a && !isWebmOpus) continue;

                String url = f.optString("url", "");
                int itag = parseItag(f.optString("itag", "0"));
                int bitrate = parseBitrate(f.optString("bitrate", "128000"));
                String mime = isM4a ? "audio/mp4" : "audio/webm";
                String qLabel = isM4a ? "Audio M4A" : "Audio Opus";
                String proxUrl = (base.length() > 0 && itag > 0)
                        ? (base + "/latest_version?id=" + id + "&itag=" + itag + "&local=true") : "";

                if (url.length() > 0) {
                    streams.add(new VideoModels.StreamOption(
                            url, mime, qLabel, itag, bitrate, 0, true, false, DEFAULT_UA, sourceLabel));
                }
                if (proxUrl.length() > 0) {
                    streams.add(new VideoModels.StreamOption(
                            proxUrl, mime, qLabel, itag, bitrate, 0, true, false, DEFAULT_UA, sourceLabel + "-Proxy"));
                }
                if (isM4a) {
                    boolean better = bestAudioItag == 0
                            || (itag == 140 && bestAudioItag != 140)
                            || (bestAudioItag != 140 && bitrate > bestAudioBitrate);
                    if (better) {
                        bestAudioDirectUrl = url.length() > 0 ? url : proxUrl;
                        bestAudioProxyUrl = proxUrl.length() > 0 ? proxUrl : url;
                        bestAudioItag = itag;
                        bestAudioBitrate = bitrate;
                    }
                }
            }

            // Pass B: Adaptive H.264 MP4 Video (1080p, 720p, 480p — skip AV1/VP9) paired with M4A audio
            if (bestAudioDirectUrl.length() > 0 || bestAudioProxyUrl.length() > 0) {
                java.util.Set<Integer> seenHeights = new java.util.HashSet<Integer>();
                for (int i = 0; i < af.length(); i++) {
                    JSONObject f = af.optJSONObject(i);
                    if (f == null) continue;
                    String type = f.optString("type", "");
                    String lowType = type.toLowerCase(Locale.US);
                    if (!lowType.contains("video/mp4") || !lowType.contains("avc1")) continue;
                    String qLabel = f.optString("qualityLabel", f.optString("resolution", ""));
                    int height = parseHeight(qLabel);
                    if (height <= 0) continue;
                    if (hasProgressive && height <= 360) continue;
                    if (height > 1080) continue;
                    if (seenHeights.contains(Integer.valueOf(height))) continue;
                    seenHeights.add(Integer.valueOf(height));

                    String url = f.optString("url", "");
                    int itag = parseItag(f.optString("itag", "0"));
                    int bitrate = parseBitrate(f.optString("bitrate", "0"));
                    String label = height + "p";
                    if (url.length() > 0 && bestAudioDirectUrl.length() > 0) {
                        streams.add(new VideoModels.StreamOption(
                                url, "video/mp4", label, itag, bitrate, height, false, false,
                                DEFAULT_UA, sourceLabel, bestAudioDirectUrl, "audio/mp4", bestAudioItag));
                    }
                    if (base.length() > 0 && itag > 0 && bestAudioProxyUrl.length() > 0) {
                        String proxUrl = base + "/latest_version?id=" + id + "&itag=" + itag + "&local=true";
                        streams.add(new VideoModels.StreamOption(
                                proxUrl, "video/mp4", label, itag, bitrate, height, false, false,
                                DEFAULT_UA, sourceLabel + "-Proxy", bestAudioProxyUrl, "audio/mp4", bestAudioItag));
                    }
                }
            }
        }

        // 3) HLS manifest if present
        String hls = j.optString("hlsUrl", "");
        if (hls.length() > 0 && !"null".equals(hls)) {
            streams.add(new VideoModels.StreamOption(
                    hls, "application/vnd.apple.mpegurl", "720p", 95, 0, 720, false, true, DEFAULT_UA, sourceLabel));
        }

        // 4) Recommended videos for Up Next
        List<VideoModels.VideoItem> related = parseVideoArray(j.optJSONArray("recommendedVideos"));

        return new VideoModels.VideoDetails(
                video,
                desc,
                subCount,
                streams,
                related,
                streams.isEmpty() ? "UNPLAYABLE" : "OK",
                streams.isEmpty() ? "Không có luồng phát từ mirror" : "",
                sourceLabel
        );
    }

    public static VideoModels.FeedPage parseSearchOrTrending(String jsonStr, String sourceLabel) throws Exception {
        JSONArray arr = new JSONArray(jsonStr);
        return new VideoModels.FeedPage(parseVideoArray(arr), "", "", sourceLabel);
    }

    private static List<VideoModels.VideoItem> parseVideoArray(JSONArray arr) {
        List<VideoModels.VideoItem> out = new ArrayList<VideoModels.VideoItem>();
        if (arr == null) return out;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject o = arr.optJSONObject(i);
            if (o == null) continue;
            String type = o.optString("type", "video");
            if (type.length() > 0 && !"video".equals(type)) continue;
            String id = o.optString("videoId", "");
            if (id.length() != 11) continue;
            String title = o.optString("title", "");
            if (title.length() == 0) continue;
            String author = o.optString("author", "");
            String authorId = o.optString("authorId", "");
            long views = o.optLong("viewCount", 0L);
            String viewsText = o.optString("viewCountText", views > 0 ? InnerTubeParser.formatViews(String.valueOf(views)) : "");
            String pub = o.optString("publishedText", "");
            int lenSec = o.optInt("lengthSeconds", 0);
            boolean isLive = o.optBoolean("liveNow", false);
            String dur = isLive ? "LIVE" : InnerTubeParser.formatDuration(lenSec);
            String thumb = pickBestThumb(o.optJSONArray("videoThumbnails"), id);
            String avatar = pickAvatarThumb(o.optJSONArray("authorThumbnails"));
            out.add(new VideoModels.VideoItem(id, title, author, authorId, viewsText, pub, dur, thumb, avatar, isLive));
        }
        return out;
    }

    private static String pickBestThumb(JSONArray arr, String videoId) {
        String chosen = "";
        int bestW = 0;
        if (arr != null) {
            for (int i = 0; i < arr.length(); i++) {
                JSONObject t = arr.optJSONObject(i);
                if (t == null) continue;
                String u = t.optString("url", "");
                int w = t.optInt("width", 0);
                if (u.startsWith("//")) u = "https:" + u;
                if (w >= 300 && w <= 640 && w >= bestW && u.length() > 0) {
                    bestW = w;
                    chosen = u;
                } else if (chosen.length() == 0 && u.startsWith("http")) {
                    chosen = u;
                }
            }
        }
        if (chosen.length() == 0 && videoId != null && videoId.length() == 11) {
            chosen = "https://i.ytimg.com/vi/" + videoId + "/hqdefault.jpg";
        }
        return chosen;
    }

    private static String pickAvatarThumb(JSONArray arr) {
        if (arr == null || arr.length() == 0) return "";
        String best = "";
        for (int i = 0; i < arr.length(); i++) {
            JSONObject t = arr.optJSONObject(i);
            if (t == null) continue;
            String u = t.optString("url", "");
            if (u.startsWith("//")) u = "https:" + u;
            if (!u.startsWith("http")) continue;
            int w = t.optInt("width", 0);
            if (w >= 72 && w <= 180) {
                return u;
            }
            best = u;
        }
        return best;
    }

    private static String pickLastThumb(JSONArray arr) {
        if (arr == null || arr.length() == 0) return "";
        JSONObject t = arr.optJSONObject(arr.length() - 1);
        if (t == null) return "";
        String u = t.optString("url", "");
        return u.startsWith("//") ? ("https:" + u) : u;
    }

    private static String stripMimeParams(String type) {
        if (type == null || type.length() == 0) return "video/mp4";
        int semi = type.indexOf(';');
        return (semi > 0 ? type.substring(0, semi) : type).trim();
    }

    private static int parseItag(String s) {
        try {
            return Integer.parseInt(s.trim());
        } catch (Throwable t) {
            return 0;
        }
    }

    private static int parseBitrate(String s) {
        try {
            return Integer.parseInt(s.trim());
        } catch (Throwable t) {
            return 0;
        }
    }

    private static int parseHeight(String q) {
        if (q == null) return 0;
        StringBuilder d = new StringBuilder();
        for (int i = 0; i < q.length(); i++) {
            char c = q.charAt(i);
            if (c >= '0' && c <= '9') d.append(c);
            else if (d.length() > 0) break;
        }
        try {
            return d.length() > 0 ? Integer.parseInt(d.toString()) : 0;
        } catch (Throwable t) {
            return 0;
        }
    }

    private static String trimSlash(String s) {
        if (s == null) return "";
        String out = s.trim();
        while (out.endsWith("/")) out = out.substring(0, out.length() - 1);
        return out;
    }
}
