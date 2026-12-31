package com.caygao.ebutyou.api;

import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Picks the safest playable stream for Android 2.3 (API 10), Android 4.4 (API 19), and modern Android.
 * Supports progressive MP4 (itag=18), adaptive H.264 HD pairs (480p/720p/1080p), HLS, M4A, and Opus audio.
 */
public final class StreamSelector {
    public static final String PREF_AUTO = "auto";
    public static final String PREF_360P = "360p";
    public static final String PREF_480P = "480p";
    public static final String PREF_720P = "720p";
    public static final String PREF_1080P = "1080p";
    public static final String PREF_AUDIO = "audio";

    private StreamSelector() {}

    public static VideoModels.StreamOption selectBest(
            List<VideoModels.StreamOption> streams,
            int apiLevel,
            String qualityPref,
            boolean audioOnlyMode) {
        if (streams == null || streams.isEmpty()) return null;

        boolean wantAudio = audioOnlyMode || PREF_AUDIO.equalsIgnoreCase(qualityPref);
        if (wantAudio) {
            VideoModels.StreamOption bestAudio = findBestAudio(streams, apiLevel >= 21);
            if (bestAudio != null) return bestAudio;
            VideoModels.StreamOption prog = findVideoAtHeight(streams, 360, false);
            if (prog != null) return prog;
        }

        // Android 2.3 - 4.0 (API <= 15): strictly prefer progressive MP4 (H.264 Baseline itag=18)
        if (apiLevel <= 15) {
            VideoModels.StreamOption prog = findVideoAtHeight(streams, 360, false);
            if (prog != null) return prog;
        }

        // Explicit 360p preference or Auto on legacy API < 21
        if (PREF_360P.equalsIgnoreCase(qualityPref)
                || (PREF_AUTO.equalsIgnoreCase(qualityPref) && apiLevel < 21)) {
            VideoModels.StreamOption prog = findVideoAtHeight(streams, 360, false);
            if (prog != null) return prog;
        }

        // Explicit 480p preference
        if (PREF_480P.equalsIgnoreCase(qualityPref)) {
            VideoModels.StreamOption v480 = findVideoAtHeight(streams, 480, true);
            if (v480 != null && v480.height >= 400) return v480;
            VideoModels.StreamOption prog = findVideoAtHeight(streams, 360, false);
            if (prog != null) return prog;
        }

        // Explicit 1080p preference
        if (PREF_1080P.equalsIgnoreCase(qualityPref) && apiLevel >= 16) {
            VideoModels.StreamOption v1080 = findVideoAtHeight(streams, 1080, true);
            if (v1080 != null && v1080.height >= 720) return v1080;
            VideoModels.StreamOption v720 = findVideoAtHeight(streams, 720, true);
            if (v720 != null && v720.height >= 480) return v720;
            VideoModels.StreamOption hls = findHls(streams);
            if (hls != null) return hls;
        }

        // Auto mode: prefer single-player streams (100% hardware-synced audio & instant routing)
        // 1) Progressive MP4 >= 480p  2) HLS 720p (API >= 16)  3) Progressive MP4 360p  4) Adaptive HD fallback
        if (PREF_AUTO.equalsIgnoreCase(qualityPref)) {
            if (apiLevel >= 16) {
                VideoModels.StreamOption progHd = findVideoAtHeight(streams, 720, false);
                if (progHd != null && progHd.height >= 480) return progHd;
                VideoModels.StreamOption hls = findHls(streams);
                if (hls != null) return hls;
            }
            VideoModels.StreamOption prog360 = findVideoAtHeight(streams, 360, false);
            if (prog360 != null) return prog360;
            if (apiLevel >= 16) {
                VideoModels.StreamOption adp = findVideoAtHeight(streams, 720, true);
                if (adp != null) return adp;
            }
        }

        // Explicit 720p preference
        if (apiLevel >= 21 && PREF_720P.equalsIgnoreCase(qualityPref)) {
            VideoModels.StreamOption v720 = findVideoAtHeight(streams, 720, true);
            if (v720 != null && v720.height >= 480) return v720;
            VideoModels.StreamOption hls = findHls(streams);
            if (hls != null) return hls;
        } else if (apiLevel >= 16 && PREF_720P.equalsIgnoreCase(qualityPref)) {
            VideoModels.StreamOption progHd = findVideoAtHeight(streams, 720, false);
            if (progHd != null && progHd.height >= 480) return progHd;
            VideoModels.StreamOption hls = findHls(streams);
            if (hls != null) return hls;
        }

        // Safe default: progressive MP4 360p (itag=18)
        VideoModels.StreamOption prog360 = findVideoAtHeight(streams, 360, false);
        if (prog360 != null) return prog360;

        // Next: any adaptive video stream
        VideoModels.StreamOption anyHd = findVideoAtHeight(streams, 720, true);
        if (anyHd != null) return anyHd;

        // Next: HLS (API >= 14)
        if (apiLevel >= 14) {
            VideoModels.StreamOption hls = findHls(streams);
            if (hls != null) return hls;
        }

        return streams.get(0);
    }

    /**
     * Deduplicates direct vs -Proxy pairs, hides Opus on API < 21, and sorts cleanly:
     * Video descending by height (1080p HD -> 720p HD -> 480p -> 360p -> HLS),
     * then Audio descending by bitrate (Opus 136k -> M4A 130k -> ...).
     */
    public static List<VideoModels.StreamOption> dedupeForPicker(
            List<VideoModels.StreamOption> streams,
            int apiLevel,
            boolean preferProxy) {
        if (streams == null || streams.isEmpty()) {
            return new ArrayList<VideoModels.StreamOption>();
        }
        Map<String, VideoModels.StreamOption> bestByKey = new LinkedHashMap<String, VideoModels.StreamOption>();
        for (int i = 0; i < streams.size(); i++) {
            VideoModels.StreamOption s = streams.get(i);
            if (s == null || s.url.length() == 0) continue;
            if (s.isAudioOnly) {
                String lowMime = s.mimeType.toLowerCase(Locale.US);
                boolean isOpus = lowMime.contains("opus") || lowMime.contains("webm");
                if (isOpus && apiLevel < 21) continue;
            }
            if (s.isAdaptivePair() && apiLevel < 16) continue;

            String key;
            if (s.isAudioOnly) {
                String lowMime = s.mimeType.toLowerCase(Locale.US);
                String codec = (lowMime.contains("opus") || lowMime.contains("webm")) ? "opus" : "m4a";
                int kbpsBucket = s.bitrate > 0 ? ((s.bitrate + 2500) / 5000) * 5 : 128;
                key = "A:" + codec + ":" + kbpsBucket;
            } else if (s.isHls) {
                key = "H:" + s.height;
            } else {
                key = "V:" + s.height + ":" + (s.isAdaptivePair() ? "adp" : "prog");
            }

            VideoModels.StreamOption prev = bestByKey.get(key);
            if (prev == null) {
                bestByKey.put(key, s);
            } else {
                boolean sIsProxy = s.source.contains("-Proxy");
                boolean pIsProxy = prev.source.contains("-Proxy");
                if (preferProxy && sIsProxy && !pIsProxy) {
                    bestByKey.put(key, s);
                } else if (!preferProxy && !sIsProxy && pIsProxy) {
                    bestByKey.put(key, s);
                }
            }
        }
        List<VideoModels.StreamOption> out = new ArrayList<VideoModels.StreamOption>(bestByKey.values());
        Collections.sort(out, new Comparator<VideoModels.StreamOption>() {
            @Override
            public int compare(VideoModels.StreamOption a, VideoModels.StreamOption b) {
                if (a.isAudioOnly != b.isAudioOnly) {
                    return a.isAudioOnly ? 1 : -1;
                }
                if (!a.isAudioOnly) {
                    if (a.isHls != b.isHls) return a.isHls ? 1 : -1;
                    if (a.height != b.height) return b.height - a.height;
                    if (a.isAdaptivePair() != b.isAdaptivePair()) return a.isAdaptivePair() ? 1 : -1;
                    return b.bitrate - a.bitrate;
                }
                return b.bitrate - a.bitrate;
            }
        });
        return out;
    }

    private static VideoModels.StreamOption findBestAudio(List<VideoModels.StreamOption> streams, boolean allowOpus) {
        // ALWAYS prefer M4A (itag=140) first for 100% reliable AudioTrack & DAC routing; Opus only if no M4A exists.
        VideoModels.StreamOption bestM4a = null;
        VideoModels.StreamOption bestOpus = null;
        for (int i = 0; i < streams.size(); i++) {
            VideoModels.StreamOption s = streams.get(i);
            if (!s.isAudioOnly) continue;
            String low = s.mimeType.toLowerCase(Locale.US);
            boolean isM4a = low.contains("mp4") || low.contains("aac") || low.contains("m4a");
            boolean isOpus = low.contains("opus") || low.contains("webm");
            if (isM4a) {
                if (bestM4a == null || (s.itag == 140 && bestM4a.itag != 140)
                        || (bestM4a.itag != 140 && s.bitrate > bestM4a.bitrate)) {
                    bestM4a = s;
                }
            } else if (allowOpus && isOpus) {
                if (bestOpus == null || s.bitrate > bestOpus.bitrate) {
                    bestOpus = s;
                }
            }
        }
        return bestM4a != null ? bestM4a : bestOpus;
    }

    private static VideoModels.StreamOption findVideoAtHeight(
            List<VideoModels.StreamOption> streams, int targetHeight, boolean allowAdaptive) {
        VideoModels.StreamOption exactProg = null;
        VideoModels.StreamOption exactAdp = null;
        VideoModels.StreamOption best = null;
        for (int i = 0; i < streams.size(); i++) {
            VideoModels.StreamOption s = streams.get(i);
            if (s.isAudioOnly || s.isHls) continue;
            if (!allowAdaptive && s.isAdaptivePair()) continue;
            if (!s.mimeType.contains("mp4") && !s.mimeType.contains("3gpp")) continue;
            if (!allowAdaptive && s.itag == 18 && targetHeight <= 360) return s;
            if (s.height == targetHeight) {
                if (!s.isAdaptivePair() && exactProg == null) exactProg = s;
                else if (s.isAdaptivePair() && exactAdp == null) exactAdp = s;
            }
            if (s.height > 0 && s.height <= targetHeight) {
                if (best == null || s.height > best.height
                        || (s.height == best.height && !s.isAdaptivePair() && best.isAdaptivePair())) {
                    best = s;
                }
            }
        }
        if (exactProg != null) return exactProg;
        if (exactAdp != null) return exactAdp;
        return best;
    }

    private static VideoModels.StreamOption findHls(List<VideoModels.StreamOption> streams) {
        for (int i = 0; i < streams.size(); i++) {
            VideoModels.StreamOption s = streams.get(i);
            if (s.isHls) return s;
        }
        return null;
    }
}
