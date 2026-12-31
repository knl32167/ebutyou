package com.caygao.ebutyou.api;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * Pure-Java parser for Piped API and Invidious API fallback mirrors.
 */
public final class PipedParser {
    private static final String DEFAULT_UA =
            "Mozilla/5.0 (Linux; Android 10) AppleWebKit/537.36 (KHTML, like Gecko) Mobile Safari/537.36";

    private PipedParser() {}

    public static VideoModels.FeedPage parsePipedSearch(String jsonStr, String source) throws Exception {
        JSONObject root = new JSONObject(jsonStr);
        JSONArray items = root.optJSONArray("items");
        List<VideoModels.VideoItem> list = parsePipedItemArray(items);
        String next = root.optString("nextpage", "");
        return new VideoModels.FeedPage(list, next, "", source);
    }

    public static VideoModels.FeedPage parsePipedTrending(String jsonStr, String source) throws Exception {
        JSONArray arr = new JSONArray(jsonStr);
        return new VideoModels.FeedPage(parsePipedItemArray(arr), "", "", source);
    }

    public static VideoModels.VideoDetails parsePipedStreams(String jsonStr, String videoId, String source) throws Exception {
        JSONObject j = new JSONObject(jsonStr);
        String title = j.optString("title", "");
        String channel = j.optString("uploader", "");
        String channelUrl = j.optString("uploaderUrl", "");
        String channelId = channelUrl.contains("/channel/") ? channelUrl.substring(channelUrl.indexOf("/channel/") + 9) : "";
        long views = j.optLong("views", 0L);
        String viewsText = views > 0 ? InnerTubeParser.formatViews(String.valueOf(views)) : "";
        String pub = j.optString("uploadDate", "");
        int durSec = j.optInt("duration", 0);
        String dur = InnerTubeParser.formatDuration(durSec);
        String thumb = j.optString("thumbnailUrl", "https://i.ytimg.com/vi/" + videoId + "/hqdefault.jpg");
        String avatar = j.optString("uploaderAvatar", "");
        boolean isLive = j.optBoolean("livestream", false);

        VideoModels.VideoItem video = new VideoModels.VideoItem(
                videoId, title, channel, channelId, viewsText, pub, dur, thumb, avatar, isLive);

        List<VideoModels.StreamOption> streams = new ArrayList<VideoModels.StreamOption>();
        boolean hasProgressive = false;
        String bestM4aUrl = "";
        int bestM4aItag = 0;
        int bestM4aBitrate = -1;

        JSONArray as = j.optJSONArray("audioStreams");
        if (as != null) {
            for (int i = 0; i < as.length(); i++) {
                JSONObject s = as.optJSONObject(i);
                if (s == null) continue;
                String url = s.optString("url", "");
                if (url.length() == 0) continue;
                String mime = s.optString("mimeType", "audio/mp4");
                String low = mime.toLowerCase(java.util.Locale.US);
                boolean isM4a = low.contains("mp4") || low.contains("aac") || low.contains("m4a");
                boolean isOpus = low.contains("opus") || low.contains("webm");
                if (isM4a || isOpus) {
                    int itag = s.optInt("itag", isM4a ? 140 : 251);
                    int bitrate = s.optInt("bitrate", 128000);
                    String cleanMime = isM4a ? "audio/mp4" : "audio/webm";
                    streams.add(new VideoModels.StreamOption(
                            url, cleanMime, isM4a ? "Audio M4A" : "Audio Opus", itag, bitrate, 0, true, false, DEFAULT_UA, source));
                    if (isM4a) {
                        boolean better = bestM4aItag == 0
                                || (itag == 140 && bestM4aItag != 140)
                                || (bestM4aItag != 140 && bitrate > bestM4aBitrate);
                        if (better) {
                            bestM4aUrl = url;
                            bestM4aItag = itag;
                            bestM4aBitrate = bitrate;
                        }
                    }
                }
            }
        }

        JSONArray vs = j.optJSONArray("videoStreams");
        if (vs != null) {
            for (int i = 0; i < vs.length(); i++) {
                JSONObject s = vs.optJSONObject(i);
                if (s == null || s.optBoolean("videoOnly", false)) continue;
                String url = s.optString("url", "");
                if (url.length() == 0) continue;
                String mime = s.optString("mimeType", "video/mp4");
                String q = s.optString("quality", "360p");
                boolean isHls = mime.contains("mpegurl") || q.toUpperCase(java.util.Locale.US).contains("HLS");
                int height = parseHeight(q);
                streams.add(new VideoModels.StreamOption(
                        url, mime, q, s.optInt("itag", 18), s.optInt("bitrate", 0), height, false, isHls, DEFAULT_UA, source));
                if (!isHls) hasProgressive = true;
            }
            if (bestM4aUrl.length() > 0) {
                java.util.Set<Integer> seenH = new java.util.HashSet<Integer>();
                for (int i = 0; i < vs.length(); i++) {
                    JSONObject s = vs.optJSONObject(i);
                    if (s == null || !s.optBoolean("videoOnly", false)) continue;
                    String url = s.optString("url", "");
                    if (url.length() == 0) continue;
                    String mime = s.optString("mimeType", "").toLowerCase(java.util.Locale.US);
                    String codec = s.optString("codec", "").toLowerCase(java.util.Locale.US);
                    if (!mime.contains("video/mp4")) continue;
                    if (codec.length() > 0 && !codec.contains("avc1")) continue;
                    String q = s.optString("quality", "");
                    int height = parseHeight(q);
                    if (height <= 0 || height > 1080) continue;
                    if (hasProgressive && height <= 360) continue;
                    if (seenH.contains(Integer.valueOf(height))) continue;
                    seenH.add(Integer.valueOf(height));
                    streams.add(new VideoModels.StreamOption(
                            url, "video/mp4", height + "p", s.optInt("itag", 0), s.optInt("bitrate", 0), height,
                            false, false, DEFAULT_UA, source, bestM4aUrl, "audio/mp4", bestM4aItag));
                }
            }
        }
        String hls = j.optString("hls", "");
        if (hls.length() > 0 && !"null".equals(hls)) {
            streams.add(new VideoModels.StreamOption(
                    hls, "application/vnd.apple.mpegurl", "720p", 95, 0, 720, false, true, DEFAULT_UA, source));
        }

        List<VideoModels.VideoItem> related = parsePipedItemArray(j.optJSONArray("relatedStreams"));
        String desc = j.optString("description", "");
        long subs = j.optLong("uploaderSubscriberCount", -1L);
        String subsText = subs > 0 ? (InnerTubeParser.formatViews(String.valueOf(subs)).replace("lượt xem", "người đăng ký")) : "";
        return new VideoModels.VideoDetails(video, desc, subsText, streams, related, streams.isEmpty() ? "UNPLAYABLE" : "OK", "", source);
    }

    private static List<VideoModels.VideoItem> parsePipedItemArray(JSONArray arr) {
        List<VideoModels.VideoItem> list = new ArrayList<VideoModels.VideoItem>();
        if (arr == null) return list;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject o = arr.optJSONObject(i);
            if (o == null) continue;
            String type = o.optString("type", "stream");
            if (!"stream".equals(type)) continue;
            String url = o.optString("url", "");
            String id = extractIdFromUrl(url);
            if (id.length() != 11) continue;
            String title = o.optString("title", "");
            String channel = o.optString("uploaderName", "");
            String uploaderUrl = o.optString("uploaderUrl", "");
            String channelId = uploaderUrl.contains("/channel/") ? uploaderUrl.substring(uploaderUrl.indexOf("/channel/") + 9) : "";
            long views = o.optLong("views", 0L);
            String viewsText = views > 0 ? InnerTubeParser.formatViews(String.valueOf(views)) : "";
            String pub = o.optString("uploadedDate", "");
            int durSec = o.optInt("duration", 0);
            boolean isLive = durSec < 0 || o.optBoolean("livestream", false);
            String dur = isLive ? "LIVE" : InnerTubeParser.formatDuration(durSec);
            String thumb = o.optString("thumbnail", "https://i.ytimg.com/vi/" + id + "/hqdefault.jpg");
            String avatar = o.optString("uploaderAvatar", "");
            list.add(new VideoModels.VideoItem(id, title, channel, channelId, viewsText, pub, dur, thumb, avatar, isLive));
        }
        return list;
    }

    public static String extractIdFromUrl(String url) {
        if (url == null) return "";
        int v = url.indexOf("v=");
        if (v >= 0 && url.length() >= v + 13) {
            return url.substring(v + 2, v + 13);
        }
        int s = url.indexOf("youtu.be/");
        if (s >= 0 && url.length() >= s + 20) {
            return url.substring(s + 9, s + 20);
        }
        int sh = url.indexOf("/shorts/");
        if (sh >= 0 && url.length() >= sh + 19) {
            return url.substring(sh + 8, sh + 19);
        }
        if (url.trim().length() == 11) return url.trim();
        return "";
    }

    private static int parseHeight(String q) {
        if (q == null) return 0;
        StringBuilder digits = new StringBuilder();
        for (int i = 0; i < q.length(); i++) {
            char c = q.charAt(i);
            if (c >= '0' && c <= '9') digits.append(c);
            else if (digits.length() > 0) break;
        }
        try {
            return digits.length() > 0 ? Integer.parseInt(digits.toString()) : 0;
        } catch (NumberFormatException e) {
            return 0;
        }
    }
}
