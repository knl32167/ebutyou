package com.caygao.ebutyou.api;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * Immutable domain models for EbutYou feeds, video details, and resolved media streams.
 */
public final class VideoModels {
    private VideoModels() {}

    public static final class VideoItem {
        public final String id;
        public final String title;
        public final String channel;
        public final String channelId;
        public final String viewsText;
        public final String publishedText;
        public final String durationText;
        public final String thumbnailUrl;
        public final String channelAvatarUrl;
        public final boolean isLive;

        public VideoItem(
                String id,
                String title,
                String channel,
                String channelId,
                String viewsText,
                String publishedText,
                String durationText,
                String thumbnailUrl,
                String channelAvatarUrl,
                boolean isLive) {
            this.id = safe(id);
            this.title = safe(title);
            this.channel = safe(channel);
            this.channelId = safe(channelId);
            this.viewsText = safe(viewsText);
            this.publishedText = safe(publishedText);
            this.durationText = safe(durationText);
            this.thumbnailUrl = safe(thumbnailUrl);
            this.channelAvatarUrl = safe(channelAvatarUrl);
            this.isLive = isLive;
        }

        public String metaLine() {
            StringBuilder sb = new StringBuilder();
            if (channel.length() > 0) sb.append(channel);
            if (viewsText.length() > 0) {
                if (sb.length() > 0) sb.append(" • ");
                sb.append(viewsText);
            }
            if (publishedText.length() > 0) {
                if (sb.length() > 0) sb.append(" • ");
                sb.append(publishedText);
            }
            return sb.toString();
        }
    }

    public static final class StreamOption {
        public final String url;
        public final String mimeType;
        public final String qualityLabel;
        public final int itag;
        public final int bitrate;
        public final int height;
        public final boolean isAudioOnly;
        public final boolean isHls;
        public final String userAgent;
        public final String source;
        public final String audioUrl;
        public final String audioMimeType;
        public final int audioItag;

        public StreamOption(
                String url,
                String mimeType,
                String qualityLabel,
                int itag,
                int bitrate,
                int height,
                boolean isAudioOnly,
                boolean isHls,
                String userAgent,
                String source) {
            this(url, mimeType, qualityLabel, itag, bitrate, height, isAudioOnly, isHls, userAgent, source, "", "", 0);
        }

        public StreamOption(
                String url,
                String mimeType,
                String qualityLabel,
                int itag,
                int bitrate,
                int height,
                boolean isAudioOnly,
                boolean isHls,
                String userAgent,
                String source,
                String audioUrl,
                String audioMimeType,
                int audioItag) {
            this.url = safe(url);
            this.mimeType = safe(mimeType);
            this.qualityLabel = safe(qualityLabel);
            this.itag = itag;
            this.bitrate = bitrate;
            this.height = height;
            this.isAudioOnly = isAudioOnly;
            this.isHls = isHls;
            this.userAgent = safe(userAgent);
            this.source = safe(source);
            this.audioUrl = safe(audioUrl);
            this.audioMimeType = safe(audioMimeType);
            this.audioItag = audioItag;
        }

        public boolean isAdaptivePair() {
            return !isAudioOnly && audioUrl.length() > 0;
        }

        public String displayLabel() {
            if (isAudioOnly) {
                int kbps = bitrate > 0 ? Math.max(32, (bitrate + 500) / 1000) : 128;
                String lower = mimeType.toLowerCase(java.util.Locale.US);
                boolean isOpus = lower.contains("opus") || lower.contains("webm");
                return (isOpus ? "Audio Opus (" : "Audio M4A (") + kbps + " kbps)";
            }
            if (isHls) {
                return (qualityLabel.length() > 0 ? qualityLabel : "HLS Auto") + " (HLS)";
            }
            if (isAdaptivePair()) {
                if (height >= 720) return height + "p HD";
                if (height > 0) return height + "p (HD)";
                return (qualityLabel.length() > 0 ? qualityLabel : "HD") + " (HD)";
            }
            String q = qualityLabel.length() > 0 ? qualityLabel : (height > 0 ? (height + "p") : "360p");
            return q + " (MP4)";
        }
    }

    public static final class VideoDetails {
        public final VideoItem video;
        public final String description;
        public final String subscriberCount;
        public final List<StreamOption> streams;
        public final List<VideoItem> relatedVideos;
        public final String playabilityStatus;
        public final String playabilityReason;
        public final String sourceUsed;

        public VideoDetails(
                VideoItem video,
                String description,
                String subscriberCount,
                List<StreamOption> streams,
                List<VideoItem> relatedVideos,
                String playabilityStatus,
                String playabilityReason,
                String sourceUsed) {
            this.video = video;
            this.description = safe(description);
            this.subscriberCount = safe(subscriberCount);
            this.streams = streams == null ? Collections.<StreamOption>emptyList()
                    : Collections.unmodifiableList(new ArrayList<StreamOption>(streams));
            this.relatedVideos = relatedVideos == null ? Collections.<VideoItem>emptyList()
                    : Collections.unmodifiableList(new ArrayList<VideoItem>(relatedVideos));
            this.playabilityStatus = safe(playabilityStatus);
            this.playabilityReason = safe(playabilityReason);
            this.sourceUsed = safe(sourceUsed);
        }
    }

    public static final class FeedPage {
        public final List<VideoItem> items;
        public final String continuation;
        public final String visitorData;
        public final String sourceUsed;

        public FeedPage(List<VideoItem> items, String continuation, String visitorData, String sourceUsed) {
            this.items = items == null ? Collections.<VideoItem>emptyList()
                    : Collections.unmodifiableList(new ArrayList<VideoItem>(items));
            this.continuation = safe(continuation);
            this.visitorData = safe(visitorData);
            this.sourceUsed = safe(sourceUsed);
        }
    }

    public static final class PlaylistPage {
        public final String id;
        public final String title;
        public final String author;
        public final List<VideoItem> items;
        public final String sourceUsed;

        public PlaylistPage(String id, String title, String author, List<VideoItem> items, String sourceUsed) {
            this.id = safe(id);
            this.title = safe(title);
            this.author = safe(author);
            this.items = items == null ? Collections.<VideoItem>emptyList()
                    : Collections.unmodifiableList(new ArrayList<VideoItem>(items));
            this.sourceUsed = safe(sourceUsed);
        }
    }

    public static final class AccountProfile {
        public final String name;
        public final String handle;
        public final String email;
        public final String avatarUrl;

        public AccountProfile(String name, String handle, String email, String avatarUrl) {
            this.name = safe(name);
            this.handle = safe(handle);
            this.email = safe(email);
            this.avatarUrl = safe(avatarUrl);
        }
    }

    /**
     * Pure-Java helper returning {fitW, fitH} preserving native videoW:videoH inside boxW x boxH.
     */
    public static int[] fitAspectRatio(int boxW, int boxH, int videoW, int videoH) {
        if (boxW <= 0 || boxH <= 0) return new int[]{0, 0};
        if (videoW <= 0 || videoH <= 0) return new int[]{boxW, boxH};
        long lhs = (long) videoW * (long) boxH;
        long rhs = (long) boxW * (long) videoH;
        if (lhs > rhs) {
            int fitH = Math.max(1, Math.round((float) boxW * (float) videoH / (float) videoW));
            return new int[]{boxW, fitH};
        } else if (lhs < rhs) {
            int fitW = Math.max(1, Math.round((float) boxH * (float) videoW / (float) videoH));
            return new int[]{fitW, boxH};
        }
        return new int[]{boxW, boxH};
    }

    private static String safe(String s) {
        return s == null ? "" : s;
    }
}
