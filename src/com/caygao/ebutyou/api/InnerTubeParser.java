package com.caygao.ebutyou.api;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Set;

/**
 * Pure-Java parser for InnerTube WEB (browse/search/next) and ANDROID_VR/IOS (player) responses.
 * Zero android.* imports — 100% JVM unit-testable.
 */
public final class InnerTubeParser {
    private InnerTubeParser() {}

    public static VideoModels.FeedPage parseFeedResponse(String jsonStr, String sourceLabel) throws Exception {
        JSONObject root = new JSONObject(jsonStr);
        String visitorData = "";
        JSONObject rc = root.optJSONObject("responseContext");
        if (rc != null) {
            visitorData = rc.optString("visitorData", "");
        }
        List<VideoModels.VideoItem> items = new ArrayList<VideoModels.VideoItem>();
        Set<String> seen = new HashSet<String>();
        String[] contRef = new String[]{""};
        walkFeedNode(root, items, seen, contRef, 0);
        return new VideoModels.FeedPage(items, contRef[0], visitorData, sourceLabel);
    }

    public static List<VideoModels.StreamOption> parsePlayerStreams(String jsonStr, String userAgent, String sourceLabel)
            throws Exception {
        JSONObject root = new JSONObject(jsonStr);
        JSONObject sd = root.optJSONObject("streamingData");
        List<VideoModels.StreamOption> out = new ArrayList<VideoModels.StreamOption>();
        if (sd == null) return out;

        JSONArray formats = sd.optJSONArray("formats");
        boolean hasProgressive = false;
        if (formats != null) {
            for (int i = 0; i < formats.length(); i++) {
                JSONObject f = formats.optJSONObject(i);
                VideoModels.StreamOption opt = parseFormatObj(f, false, userAgent, sourceLabel);
                if (opt != null) {
                    out.add(opt);
                    hasProgressive = true;
                }
            }
        }

        JSONArray adaptive = sd.optJSONArray("adaptiveFormats");
        if (adaptive != null) {
            String bestM4aUrl = "";
            int bestM4aItag = 0;
            int bestM4aBitrate = -1;
            for (int i = 0; i < adaptive.length(); i++) {
                JSONObject f = adaptive.optJSONObject(i);
                if (f == null) continue;
                String mime = f.optString("mimeType", "").toLowerCase(java.util.Locale.US);
                if (mime.startsWith("audio/")) {
                    VideoModels.StreamOption opt = parseFormatObj(f, true, userAgent, sourceLabel);
                    if (opt != null) {
                        out.add(opt);
                        if (mime.contains("audio/mp4")) {
                            boolean better = bestM4aItag == 0
                                    || (opt.itag == 140 && bestM4aItag != 140)
                                    || (bestM4aItag != 140 && opt.bitrate > bestM4aBitrate);
                            if (better) {
                                bestM4aUrl = opt.url;
                                bestM4aItag = opt.itag;
                                bestM4aBitrate = opt.bitrate;
                            }
                        }
                    }
                }
            }
            if (bestM4aUrl.length() > 0) {
                Set<Integer> seenH = new HashSet<Integer>();
                for (int i = 0; i < adaptive.length(); i++) {
                    JSONObject f = adaptive.optJSONObject(i);
                    if (f == null) continue;
                    String mime = f.optString("mimeType", "").toLowerCase(java.util.Locale.US);
                    if (!mime.startsWith("video/mp4") || !mime.contains("avc1")) continue;
                    String url = f.optString("url", "");
                    if (url.length() == 0) continue;
                    int height = f.optInt("height", 0);
                    if (height <= 0 || height > 1080) continue;
                    if (hasProgressive && height <= 360) continue;
                    if (seenH.contains(Integer.valueOf(height))) continue;
                    seenH.add(Integer.valueOf(height));
                    int itag = f.optInt("itag", 0);
                    int bitrate = f.optInt("bitrate", f.optInt("averageBitrate", 0));
                    out.add(new VideoModels.StreamOption(
                            url, "video/mp4", height + "p", itag, bitrate, height, false, false,
                            userAgent, sourceLabel, bestM4aUrl, "audio/mp4", bestM4aItag));
                }
            }
        }

        String hls = sd.optString("hlsManifestUrl", "");
        if (hls.length() > 0) {
            out.add(new VideoModels.StreamOption(
                    hls,
                    "application/vnd.apple.mpegurl",
                    "720p",
                    95,
                    0,
                    720,
                    false,
                    true,
                    userAgent,
                    sourceLabel
            ));
        }
        return out;
    }

    public static String parsePlayabilityStatus(String jsonStr) {
        try {
            JSONObject root = new JSONObject(jsonStr);
            JSONObject ps = root.optJSONObject("playabilityStatus");
            return ps == null ? "" : ps.optString("status", "");
        } catch (Throwable t) {
            return "";
        }
    }

    public static String parsePlayabilityReason(String jsonStr) {
        try {
            JSONObject root = new JSONObject(jsonStr);
            JSONObject ps = root.optJSONObject("playabilityStatus");
            return ps == null ? "" : ps.optString("reason", "");
        } catch (Throwable t) {
            return "";
        }
    }

    public static VideoModels.VideoItem parseVideoMetadataFromPlayer(String jsonStr, VideoModels.VideoItem fallback) {
        try {
            JSONObject root = new JSONObject(jsonStr);
            JSONObject vd = root.optJSONObject("videoDetails");
            if (vd == null) return fallback;
            String id = vd.optString("videoId", fallback != null ? fallback.id : "");
            String title = vd.optString("title", fallback != null ? fallback.title : "");
            String author = vd.optString("author", fallback != null ? fallback.channel : "");
            String channelId = vd.optString("channelId", fallback != null ? fallback.channelId : "");
            String viewCount = vd.optString("viewCount", "");
            String viewsText = viewCount.length() > 0 ? formatViews(viewCount) : (fallback != null ? fallback.viewsText : "");
            int lenSec = vd.optInt("lengthSeconds", 0);
            String dur = lenSec > 0 ? formatDuration(lenSec) : (fallback != null ? fallback.durationText : "");
            String thumb = pickLastThumbUrl(vd.optJSONObject("thumbnail"));
            if (thumb.length() == 0 && id.length() > 0) {
                thumb = "https://i.ytimg.com/vi/" + id + "/hqdefault.jpg";
            }
            boolean isLive = vd.optBoolean("isLiveContent", false) && lenSec == 0;
            String avatar = fallback != null ? fallback.channelAvatarUrl : "";
            String pub = fallback != null ? fallback.publishedText : "";
            return new VideoModels.VideoItem(id, title, author, channelId, viewsText, pub, dur, thumb, avatar, isLive);
        } catch (Throwable t) {
            return fallback;
        }
    }

    public static String parseDescriptionFromPlayer(String jsonStr) {
        try {
            JSONObject root = new JSONObject(jsonStr);
            JSONObject vd = root.optJSONObject("videoDetails");
            return vd == null ? "" : vd.optString("shortDescription", "");
        } catch (Throwable t) {
            return "";
        }
    }

    public static final class NextDetails {
        public final String description;
        public final String subscriberCount;
        public final String channelAvatarUrl;
        public final List<VideoModels.VideoItem> relatedVideos;

        public NextDetails(String description, String subscriberCount, String channelAvatarUrl, List<VideoModels.VideoItem> relatedVideos) {
            this.description = description == null ? "" : description;
            this.subscriberCount = subscriberCount == null ? "" : subscriberCount;
            this.channelAvatarUrl = channelAvatarUrl == null ? "" : channelAvatarUrl;
            this.relatedVideos = relatedVideos;
        }
    }

    public static NextDetails parseNextResponse(String jsonStr) throws Exception {
        JSONObject root = new JSONObject(jsonStr);
        String[] subRef = new String[]{""};
        String[] avatarRef = new String[]{""};
        String[] descRef = new String[]{""};
        List<VideoModels.VideoItem> related = new ArrayList<VideoModels.VideoItem>();
        Set<String> seen = new HashSet<String>();
        String[] contRef = new String[]{""};
        walkNextNode(root, related, seen, contRef, descRef, subRef, avatarRef, 0);
        return new NextDetails(descRef[0], subRef[0], avatarRef[0], related);
    }

    public static List<String> parseSearchSuggestions(String jsonStr) {
        List<String> out = new ArrayList<String>();
        try {
            JSONArray arr = new JSONArray(jsonStr);
            if (arr.length() >= 2) {
                JSONArray items = arr.optJSONArray(1);
                if (items != null) {
                    for (int i = 0; i < items.length(); i++) {
                        String s = items.optString(i, "").trim();
                        if (s.length() > 0) out.add(s);
                    }
                }
            }
        } catch (Throwable ignored) {
        }
        return out;
    }

    private static VideoModels.StreamOption parseFormatObj(JSONObject f, boolean isAudioOnly, String userAgent, String sourceLabel) {
        if (f == null) return null;
        String url = f.optString("url", "");
        if (url.length() == 0) return null;
        String mime = f.optString("mimeType", "");
        String qLabel = f.optString("qualityLabel", f.optString("audioQuality", ""));
        int itag = f.optInt("itag", 0);
        int bitrate = f.optInt("bitrate", f.optInt("averageBitrate", 0));
        int height = f.optInt("height", 0);
        return new VideoModels.StreamOption(url, mime, qLabel, itag, bitrate, height, isAudioOnly, false, userAgent, sourceLabel);
    }

    private static void walkFeedNode(
            Object node,
            List<VideoModels.VideoItem> items,
            Set<String> seen,
            String[] contRef,
            int depth) {
        if (node == null || depth > 22) return;
        if (node instanceof JSONObject) {
            JSONObject obj = (JSONObject) node;
            if (obj.has("videoRenderer")) {
                VideoModels.VideoItem vi = parseVideoRenderer(obj.optJSONObject("videoRenderer"));
                addIfUnique(vi, items, seen);
                return;
            }
            if (obj.has("compactVideoRenderer")) {
                VideoModels.VideoItem vi = parseVideoRenderer(obj.optJSONObject("compactVideoRenderer"));
                addIfUnique(vi, items, seen);
                return;
            }
            if (obj.has("gridVideoRenderer")) {
                VideoModels.VideoItem vi = parseVideoRenderer(obj.optJSONObject("gridVideoRenderer"));
                addIfUnique(vi, items, seen);
                return;
            }
            if (obj.has("lockupViewModel")) {
                VideoModels.VideoItem vi = parseLockupViewModel(obj.optJSONObject("lockupViewModel"));
                addIfUnique(vi, items, seen);
                return;
            }
            if (contRef[0].length() == 0 && obj.has("continuationCommand")) {
                JSONObject cc = obj.optJSONObject("continuationCommand");
                if (cc != null) {
                    String tok = cc.optString("token", "");
                    if (tok.length() > 10) contRef[0] = tok;
                }
            }
            Iterator<String> keys = obj.keys();
            while (keys.hasNext()) {
                String k = keys.next();
                if ("trackingParams".equals(k) || "responseContext".equals(k)) continue;
                walkFeedNode(obj.opt(k), items, seen, contRef, depth + 1);
            }
        } else if (node instanceof JSONArray) {
            JSONArray arr = (JSONArray) node;
            for (int i = 0; i < arr.length(); i++) {
                walkFeedNode(arr.opt(i), items, seen, contRef, depth + 1);
            }
        }
    }

    private static void walkNextNode(
            Object node,
            List<VideoModels.VideoItem> related,
            Set<String> seen,
            String[] contRef,
            String[] descRef,
            String[] subRef,
            String[] avatarRef,
            int depth) {
        if (node == null || depth > 24) return;
        if (node instanceof JSONObject) {
            JSONObject obj = (JSONObject) node;
            if (obj.has("videoSecondaryInfoRenderer")) {
                JSONObject sec = obj.optJSONObject("videoSecondaryInfoRenderer");
                if (sec != null) {
                    if (descRef[0].length() == 0) {
                        descRef[0] = readText(sec.optJSONObject("attributedDescription"));
                        if (descRef[0].length() == 0) {
                            descRef[0] = readText(sec.optJSONObject("description"));
                        }
                    }
                    JSONObject owner = sec.optJSONObject("owner");
                    if (owner != null) {
                        JSONObject vor = owner.optJSONObject("videoOwnerRenderer");
                        if (vor != null) {
                            if (subRef[0].length() == 0) {
                                subRef[0] = readText(vor.optJSONObject("subscriberCountText"));
                            }
                            if (avatarRef[0].length() == 0) {
                                avatarRef[0] = pickLastThumbUrl(vor.optJSONObject("thumbnail"));
                            }
                        }
                    }
                }
            }
            if (obj.has("compactVideoRenderer")) {
                addIfUnique(parseVideoRenderer(obj.optJSONObject("compactVideoRenderer")), related, seen);
                return;
            }
            if (obj.has("lockupViewModel")) {
                addIfUnique(parseLockupViewModel(obj.optJSONObject("lockupViewModel")), related, seen);
                return;
            }
            Iterator<String> keys = obj.keys();
            while (keys.hasNext()) {
                String k = keys.next();
                if ("trackingParams".equals(k) || "responseContext".equals(k)) continue;
                walkNextNode(obj.opt(k), related, seen, contRef, descRef, subRef, avatarRef, depth + 1);
            }
        } else if (node instanceof JSONArray) {
            JSONArray arr = (JSONArray) node;
            for (int i = 0; i < arr.length(); i++) {
                walkNextNode(arr.opt(i), related, seen, contRef, descRef, subRef, avatarRef, depth + 1);
            }
        }
    }

    private static VideoModels.VideoItem parseVideoRenderer(JSONObject vr) {
        if (vr == null) return null;
        String id = vr.optString("videoId", "");
        if (id.length() != 11) return null;
        String title = readText(vr.optJSONObject("title"));
        if (title.length() == 0) return null;

        String channel = readText(vr.optJSONObject("ownerText"));
        if (channel.length() == 0) channel = readText(vr.optJSONObject("longBylineText"));
        if (channel.length() == 0) channel = readText(vr.optJSONObject("shortBylineText"));

        String channelId = extractBrowseId(vr.optJSONObject("ownerText"));
        if (channelId.length() == 0) channelId = extractBrowseId(vr.optJSONObject("shortBylineText"));

        String views = readText(vr.optJSONObject("shortViewCountText"));
        if (views.length() == 0) views = readText(vr.optJSONObject("viewCountText"));

        String pub = readText(vr.optJSONObject("publishedTimeText"));
        String dur = readText(vr.optJSONObject("lengthText"));
        boolean isLive = dur.length() == 0 && vr.optJSONArray("badges") != null
                && vr.optJSONArray("badges").toString().contains("LIVE");
        if (isLive && dur.length() == 0) dur = "LIVE";

        String thumb = pickBestThumbUrl(vr.optJSONObject("thumbnail"));
        if (thumb.length() == 0) {
            thumb = "https://i.ytimg.com/vi/" + id + "/hqdefault.jpg";
        }
        String avatar = "";
        JSONObject chThumb = vr.optJSONObject("channelThumbnailSupportedRenderers");
        if (chThumb != null) {
            JSONObject ctr = chThumb.optJSONObject("channelThumbnailWithLinkRenderer");
            if (ctr != null) avatar = pickLastThumbUrl(ctr.optJSONObject("thumbnail"));
        }
        if (avatar.length() == 0) {
            avatar = pickLastThumbUrl(vr.optJSONObject("channelThumbnail"));
        }
        if (avatar.length() == 0) {
            avatar = pickAvatarFromSources(extractAvatarSources(vr.optJSONObject("avatar")));
        }
        return new VideoModels.VideoItem(id, title, channel, channelId, views, pub, dur, thumb, avatar, isLive);
    }

    private static VideoModels.VideoItem parseLockupViewModel(JSONObject vm) {
        if (vm == null) return null;
        String contentType = vm.optString("contentType", "");
        if (contentType.length() > 0 && !contentType.contains("VIDEO")) return null;
        String id = vm.optString("contentId", "");
        if (id.length() != 11) return null;
        String title = "";
        String channel = "";
        String views = "";
        String pub = "";
        String dur = "";
        String thumb = "https://i.ytimg.com/vi/" + id + "/hqdefault.jpg";
        String avatar = "";

        JSONObject meta = vm.optJSONObject("metadata");
        if (meta != null) {
            JSONObject lmv = meta.optJSONObject("lockupMetadataViewModel");
            if (lmv != null) {
                title = readText(lmv.optJSONObject("title"));
                avatar = pickAvatarFromSources(extractAvatarSources(lmv.optJSONObject("image")));
                JSONObject md = lmv.optJSONObject("metadata");
                if (md != null) {
                    JSONObject cmv = md.optJSONObject("contentMetadataViewModel");
                    if (cmv != null) {
                        JSONArray rows = cmv.optJSONArray("metadataRows");
                        if (rows != null) {
                            if (rows.length() >= 1) {
                                JSONObject r0 = rows.optJSONObject(0);
                                JSONArray parts0 = r0 == null ? null : r0.optJSONArray("metadataParts");
                                if (parts0 != null && parts0.length() > 0) {
                                    channel = readText(parts0.optJSONObject(0).optJSONObject("text"));
                                }
                            }
                            if (rows.length() >= 2) {
                                JSONObject r1 = rows.optJSONObject(1);
                                JSONArray parts1 = r1 == null ? null : r1.optJSONArray("metadataParts");
                                if (parts1 != null) {
                                    if (parts1.length() >= 1) views = readText(parts1.optJSONObject(0).optJSONObject("text"));
                                    if (parts1.length() >= 2) pub = readText(parts1.optJSONObject(1).optJSONObject("text"));
                                }
                            }
                        }
                    }
                }
            }
        }
        if (title.length() == 0) return null;
        return new VideoModels.VideoItem(id, title, channel, "", views, pub, dur, thumb, avatar, false);
    }

    private static void addIfUnique(VideoModels.VideoItem vi, List<VideoModels.VideoItem> list, Set<String> seen) {
        if (vi == null || vi.id.length() == 0 || seen.contains(vi.id)) return;
        seen.add(vi.id);
        list.add(vi);
    }

    private static String extractBrowseId(JSONObject obj) {
        if (obj == null) return "";
        JSONArray runs = obj.optJSONArray("runs");
        if (runs == null || runs.length() == 0) return "";
        JSONObject r0 = runs.optJSONObject(0);
        if (r0 == null) return "";
        JSONObject nav = r0.optJSONObject("navigationEndpoint");
        if (nav == null) return "";
        JSONObject be = nav.optJSONObject("browseEndpoint");
        return be == null ? "" : be.optString("browseId", "");
    }

    static String readText(JSONObject obj) {
        if (obj == null) return "";
        if (obj.has("simpleText")) return obj.optString("simpleText", "");
        if (obj.has("content")) return obj.optString("content", "");
        JSONArray runs = obj.optJSONArray("runs");
        if (runs != null) {
            StringBuilder sb = new StringBuilder();
            for (int i = 0; i < runs.length(); i++) {
                JSONObject r = runs.optJSONObject(i);
                if (r != null) sb.append(r.optString("text", ""));
            }
            return sb.toString();
        }
        return "";
    }

    private static String pickBestThumbUrl(JSONObject thumbObj) {
        if (thumbObj == null) return "";
        JSONArray arr = thumbObj.optJSONArray("thumbnails");
        if (arr == null || arr.length() == 0) return "";
        String chosen = "";
        int bestWidth = 0;
        for (int i = 0; i < arr.length(); i++) {
            JSONObject t = arr.optJSONObject(i);
            if (t == null) continue;
            String u = t.optString("url", "");
            int w = t.optInt("width", 0);
            if (u.startsWith("//")) u = "https:" + u;
            // Pick crisp 320-640px thumbnail to keep RAM low on Android 2.3/4.4
            if (w >= 300 && w <= 640 && w >= bestWidth) {
                bestWidth = w;
                chosen = u;
            } else if (chosen.length() == 0) {
                chosen = u;
            }
        }
        return chosen;
    }

    private static JSONArray extractAvatarSources(JSONObject holder) {
        if (holder == null) return null;
        JSONObject davm = holder.optJSONObject("decoratedAvatarViewModel");
        if (davm == null) return null;
        JSONObject av = davm.optJSONObject("avatar");
        if (av == null) return null;
        JSONObject avm = av.optJSONObject("avatarViewModel");
        if (avm == null) return null;
        JSONObject img = avm.optJSONObject("image");
        return img == null ? null : img.optJSONArray("sources");
    }

    private static String pickAvatarFromSources(JSONArray arr) {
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

    private static String pickLastThumbUrl(JSONObject thumbObj) {
        if (thumbObj == null) return "";
        JSONArray arr = thumbObj.optJSONArray("thumbnails");
        if (arr == null || arr.length() == 0) return "";
        JSONObject t = arr.optJSONObject(arr.length() - 1);
        if (t == null) return "";
        String u = t.optString("url", "");
        return u.startsWith("//") ? ("https:" + u) : u;
    }

    public static String formatDuration(int totalSeconds) {
        if (totalSeconds <= 0) return "";
        int h = totalSeconds / 3600;
        int m = (totalSeconds % 3600) / 60;
        int s = totalSeconds % 60;
        if (h > 0) {
            return h + ":" + two(m) + ":" + two(s);
        }
        return m + ":" + two(s);
    }

    public static String formatViews(String rawCount) {
        try {
            long n = Long.parseLong(rawCount.trim());
            if (n >= 1000000000L) return String.format(java.util.Locale.US, "%.1fT lượt xem", n / 1e9);
            if (n >= 1000000L) return String.format(java.util.Locale.US, "%.1fTr lượt xem", n / 1e6);
            if (n >= 1000L) return String.format(java.util.Locale.US, "%.1fN lượt xem", n / 1e3);
            return n + " lượt xem";
        } catch (Throwable t) {
            return rawCount;
        }
    }

    public static VideoModels.AccountProfile parseAccountMenu(String jsonStr) {
        try {
            JSONObject root = new JSONObject(jsonStr);
            return walkAccountHeader(root, 0);
        } catch (Throwable ignored) {
            return null;
        }
    }

    private static VideoModels.AccountProfile walkAccountHeader(Object node, int depth) {
        if (node == null || depth > 14) return null;
        if (node instanceof JSONObject) {
            JSONObject obj = (JSONObject) node;
            JSONObject hdr = obj.optJSONObject("activeAccountHeaderRenderer");
            if (hdr != null) {
                String name = readText(hdr.optJSONObject("accountName")).trim();
                String handle = readText(hdr.optJSONObject("channelHandle")).trim();
                String email = readText(hdr.optJSONObject("email")).trim();
                String avatarUrl = pickLastThumbUrl(hdr.optJSONObject("accountPhoto")).trim();
                if (name.length() > 0 || handle.length() > 0 || email.length() > 0) {
                    return new VideoModels.AccountProfile(name, handle, email, avatarUrl);
                }
            }
            Iterator<?> it = obj.keys();
            while (it.hasNext()) {
                String k = String.valueOf(it.next());
                VideoModels.AccountProfile found = walkAccountHeader(obj.opt(k), depth + 1);
                if (found != null) return found;
            }
        } else if (node instanceof JSONArray) {
            JSONArray arr = (JSONArray) node;
            for (int i = 0; i < arr.length(); i++) {
                VideoModels.AccountProfile found = walkAccountHeader(arr.opt(i), depth + 1);
                if (found != null) return found;
            }
        }
        return null;
    }

    private static String two(int v) {
        return v < 10 ? ("0" + v) : String.valueOf(v);
    }
}
