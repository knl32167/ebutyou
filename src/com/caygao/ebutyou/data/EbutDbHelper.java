package com.caygao.ebutyou.data;

import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;
import android.database.sqlite.SQLiteOpenHelper;

import com.caygao.ebutyou.api.VideoModels;

import java.util.ArrayList;
import java.util.List;

/**
 * Local SQLite storage for watch history, saved favorites, subscribed channels, and search history.
 */
public final class EbutDbHelper extends SQLiteOpenHelper {
    private static final String DB_NAME = "ebutyou.db";
    private static final int DB_VERSION = 2;

    private static final String T_HISTORY = "watch_history";
    private static final String T_SAVED = "saved_videos";
    private static final String T_SUBS = "subscribed_channels";
    private static final String T_SEARCH = "search_history";
    private static final String T_DOWNLOADS = "downloaded_media";

    public static final class DownloadedItem {
        public final String id;
        public final String videoId;
        public final String title;
        public final String channel;
        public final String mediaType;
        public final String quality;
        public final String playlistName;
        public final String fileUri;
        public final long sizeBytes;
        public final long downloadedAt;

        public DownloadedItem(
                String id, String videoId, String title, String channel,
                String mediaType, String quality, String playlistName,
                String fileUri, long sizeBytes, long downloadedAt) {
            this.id = id == null ? "" : id;
            this.videoId = videoId == null ? "" : videoId;
            this.title = title == null ? "" : title;
            this.channel = channel == null ? "" : channel;
            this.mediaType = mediaType == null ? "video" : mediaType;
            this.quality = quality == null ? "" : quality;
            this.playlistName = playlistName == null ? "" : playlistName;
            this.fileUri = fileUri == null ? "" : fileUri;
            this.sizeBytes = sizeBytes;
            this.downloadedAt = downloadedAt;
        }
    }

    public EbutDbHelper(Context context) {
        super(context, DB_NAME, null, DB_VERSION);
    }

    @Override
    public void onCreate(SQLiteDatabase db) {
        String videoCols = "id TEXT PRIMARY KEY, title TEXT, channel TEXT, channel_id TEXT, "
                + "views_text TEXT, published_text TEXT, duration_text TEXT, "
                + "thumbnail_url TEXT, avatar_url TEXT, is_live INTEGER, updated_at INTEGER";
        db.execSQL("CREATE TABLE IF NOT EXISTS " + T_HISTORY + " (" + videoCols + ")");
        db.execSQL("CREATE TABLE IF NOT EXISTS " + T_SAVED + " (" + videoCols + ")");
        db.execSQL("CREATE TABLE IF NOT EXISTS " + T_SUBS
                + " (channel_id TEXT PRIMARY KEY, channel_name TEXT, avatar_url TEXT, updated_at INTEGER)");
        db.execSQL("CREATE TABLE IF NOT EXISTS " + T_SEARCH
                + " (query TEXT PRIMARY KEY, updated_at INTEGER)");
        db.execSQL("CREATE TABLE IF NOT EXISTS " + T_DOWNLOADS
                + " (id TEXT PRIMARY KEY, video_id TEXT, title TEXT, channel TEXT, "
                + "media_type TEXT, quality TEXT, playlist_name TEXT, file_uri TEXT, "
                + "size_bytes INTEGER, downloaded_at INTEGER)");
    }

    @Override
    public void onUpgrade(SQLiteDatabase db, int oldVersion, int newVersion) {
        onCreate(db);
    }

    public synchronized void recordWatch(VideoModels.VideoItem v) {
        if (v == null || v.id.length() == 0) return;
        SQLiteDatabase db = getWritableDatabase();
        db.insertWithOnConflict(T_HISTORY, null, toVideoValues(v), SQLiteDatabase.CONFLICT_REPLACE);
        // Trim to last 200 items
        db.execSQL("DELETE FROM " + T_HISTORY + " WHERE id NOT IN (SELECT id FROM " + T_HISTORY
                + " ORDER BY updated_at DESC LIMIT 200)");
    }

    public synchronized List<VideoModels.VideoItem> getWatchHistory(int limit) {
        return queryVideos(T_HISTORY, limit);
    }

    public synchronized void clearWatchHistory() {
        getWritableDatabase().delete(T_HISTORY, null, null);
    }

    public synchronized boolean isSaved(String videoId) {
        if (videoId == null || videoId.length() == 0) return false;
        Cursor c = getReadableDatabase().rawQuery(
                "SELECT 1 FROM " + T_SAVED + " WHERE id = ? LIMIT 1", new String[]{videoId});
        try {
            return c.moveToFirst();
        } finally {
            c.close();
        }
    }

    public synchronized boolean toggleSaved(VideoModels.VideoItem v) {
        if (v == null || v.id.length() == 0) return false;
        SQLiteDatabase db = getWritableDatabase();
        if (isSaved(v.id)) {
            db.delete(T_SAVED, "id = ?", new String[]{v.id});
            return false;
        }
        db.insertWithOnConflict(T_SAVED, null, toVideoValues(v), SQLiteDatabase.CONFLICT_REPLACE);
        return true;
    }

    public synchronized List<VideoModels.VideoItem> getSavedVideos() {
        return queryVideos(T_SAVED, 300);
    }

    public synchronized boolean isSubscribed(String channelKey) {
        if (channelKey == null || channelKey.length() == 0) return false;
        Cursor c = getReadableDatabase().rawQuery(
                "SELECT 1 FROM " + T_SUBS + " WHERE channel_id = ? LIMIT 1", new String[]{channelKey});
        try {
            return c.moveToFirst();
        } finally {
            c.close();
        }
    }

    public synchronized boolean toggleSubscribed(String channelId, String channelName, String avatarUrl) {
        String key = (channelId != null && channelId.length() > 0) ? channelId : channelName;
        if (key == null || key.length() == 0) return false;
        SQLiteDatabase db = getWritableDatabase();
        if (isSubscribed(key)) {
            db.delete(T_SUBS, "channel_id = ?", new String[]{key});
            return false;
        }
        ContentValues cv = new ContentValues();
        cv.put("channel_id", key);
        cv.put("channel_name", channelName == null ? key : channelName);
        cv.put("avatar_url", avatarUrl == null ? "" : avatarUrl);
        cv.put("updated_at", System.currentTimeMillis());
        db.insertWithOnConflict(T_SUBS, null, cv, SQLiteDatabase.CONFLICT_REPLACE);
        return true;
    }

    public synchronized int getSubscribedCount() {
        Cursor c = getReadableDatabase().rawQuery("SELECT COUNT(*) FROM " + T_SUBS, null);
        try {
            return c.moveToFirst() ? c.getInt(0) : 0;
        } finally {
            c.close();
        }
    }

    public synchronized List<String> getSubscribedChannelNames() {
        List<String> out = new ArrayList<String>();
        Cursor c = getReadableDatabase().rawQuery(
                "SELECT channel_name FROM " + T_SUBS + " ORDER BY updated_at DESC LIMIT 50", null);
        try {
            while (c.moveToNext()) {
                out.add(c.getString(0));
            }
        } finally {
            c.close();
        }
        return out;
    }

    public synchronized void recordSearch(String query) {
        if (query == null) return;
        String q = query.trim();
        if (q.length() == 0) return;
        ContentValues cv = new ContentValues();
        cv.put("query", q);
        cv.put("updated_at", System.currentTimeMillis());
        SQLiteDatabase db = getWritableDatabase();
        db.insertWithOnConflict(T_SEARCH, null, cv, SQLiteDatabase.CONFLICT_REPLACE);
        db.execSQL("DELETE FROM " + T_SEARCH + " WHERE query NOT IN (SELECT query FROM " + T_SEARCH
                + " ORDER BY updated_at DESC LIMIT 30)");
    }

    public synchronized List<String> getRecentSearches(int limit) {
        List<String> out = new ArrayList<String>();
        Cursor c = getReadableDatabase().rawQuery(
                "SELECT query FROM " + T_SEARCH + " ORDER BY updated_at DESC LIMIT " + Math.max(1, limit), null);
        try {
            while (c.moveToNext()) {
                out.add(c.getString(0));
            }
        } finally {
            c.close();
        }
        return out;
    }

    public synchronized void recordDownload(DownloadedItem item) {
        if (item == null || item.id.length() == 0) return;
        ContentValues cv = new ContentValues();
        cv.put("id", item.id);
        cv.put("video_id", item.videoId);
        cv.put("title", item.title);
        cv.put("channel", item.channel);
        cv.put("media_type", item.mediaType);
        cv.put("quality", item.quality);
        cv.put("playlist_name", item.playlistName);
        cv.put("file_uri", item.fileUri);
        cv.put("size_bytes", item.sizeBytes);
        cv.put("downloaded_at", item.downloadedAt);
        getWritableDatabase().insertWithOnConflict(T_DOWNLOADS, null, cv, SQLiteDatabase.CONFLICT_REPLACE);
    }

    public synchronized List<DownloadedItem> getDownloadedItems(String mediaTypeFilter, String playlistFilter) {
        List<DownloadedItem> out = new ArrayList<DownloadedItem>();
        StringBuilder sql = new StringBuilder(
                "SELECT id, video_id, title, channel, media_type, quality, playlist_name, file_uri, size_bytes, downloaded_at FROM "
                        + T_DOWNLOADS + " WHERE 1=1");
        List<String> args = new ArrayList<String>();
        if (mediaTypeFilter != null && mediaTypeFilter.length() > 0 && !"all".equals(mediaTypeFilter)) {
            sql.append(" AND media_type = ?");
            args.add(mediaTypeFilter);
        }
        if (playlistFilter != null && playlistFilter.length() > 0) {
            sql.append(" AND playlist_name = ?");
            args.add(playlistFilter);
        }
        sql.append(" ORDER BY downloaded_at DESC LIMIT 400");
        Cursor c = getReadableDatabase().rawQuery(
                sql.toString(), args.toArray(new String[args.size()]));
        try {
            while (c.moveToNext()) {
                out.add(new DownloadedItem(
                        c.getString(0), c.getString(1), c.getString(2), c.getString(3),
                        c.getString(4), c.getString(5), c.getString(6), c.getString(7),
                        c.getLong(8), c.getLong(9)));
            }
        } finally {
            c.close();
        }
        return out;
    }

    public synchronized List<String> getDownloadedPlaylists() {
        List<String> out = new ArrayList<String>();
        Cursor c = getReadableDatabase().rawQuery(
                "SELECT DISTINCT playlist_name FROM " + T_DOWNLOADS
                        + " WHERE playlist_name IS NOT NULL AND length(playlist_name) > 0 ORDER BY playlist_name ASC",
                null);
        try {
            while (c.moveToNext()) {
                out.add(c.getString(0));
            }
        } finally {
            c.close();
        }
        return out;
    }

    public synchronized void deleteDownloadedItem(String id) {
        if (id == null || id.length() == 0) return;
        getWritableDatabase().delete(T_DOWNLOADS, "id = ?", new String[]{id});
    }

    public synchronized List<String> getHabitSeeds() {
        List<String> out = new ArrayList<String>();
        java.util.HashSet<String> seen = new java.util.HashSet<String>();
        List<String> searches = getRecentSearches(6);
        for (int i = 0; i < searches.size() && i < 4; i++) {
            addHabitSeed(out, seen, searches.get(i));
        }
        List<VideoModels.VideoItem> hist = getWatchHistory(15);
        for (int i = 0; i < hist.size() && i < 6; i++) {
            VideoModels.VideoItem v = hist.get(i);
            if (v.channel.trim().length() > 0 && !"youtube".equalsIgnoreCase(v.channel.trim())) {
                addHabitSeed(out, seen, v.channel);
            }
            String kw = cleanTitleSeed(v.title);
            if (kw.length() > 0) addHabitSeed(out, seen, kw);
        }
        List<VideoModels.VideoItem> saved = getSavedVideos();
        for (int i = 0; i < saved.size() && i < 4; i++) {
            VideoModels.VideoItem v = saved.get(i);
            if (v.channel.trim().length() > 0) {
                addHabitSeed(out, seen, v.channel);
            } else {
                String kw = cleanTitleSeed(v.title);
                if (kw.length() > 0) addHabitSeed(out, seen, kw);
            }
        }
        Cursor c = getReadableDatabase().rawQuery(
                "SELECT channel_name FROM " + T_SUBS + " ORDER BY updated_at DESC LIMIT 4", null);
        try {
            while (c.moveToNext()) {
                addHabitSeed(out, seen, c.getString(0));
            }
        } finally {
            c.close();
        }
        return out;
    }

    private static void addHabitSeed(List<String> out, java.util.HashSet<String> seen, String raw) {
        if (raw == null || out.size() >= 12) return;
        String trimmed = raw.trim();
        if (trimmed.length() < 2) return;
        String key = trimmed.toLowerCase(java.util.Locale.US);
        if (seen.add(key)) out.add(trimmed);
    }

    private static String cleanTitleSeed(String title) {
        if (title == null) return "";
        StringBuilder cleaned = new StringBuilder(title.length());
        int skipDepth = 0;
        for (int i = 0; i < title.length(); i++) {
            char ch = title.charAt(i);
            if (ch == '[' || ch == '(' || ch == '\u3010') {
                skipDepth++;
            } else if (ch == ']' || ch == ')' || ch == '\u3011') {
                if (skipDepth > 0) skipDepth--;
            } else if (skipDepth == 0) {
                cleaned.append(ch);
            }
        }
        String[] parts = cleaned.toString().split("\\s+");
        StringBuilder out = new StringBuilder();
        int count = 0;
        for (int i = 0; i < parts.length && count < 5; i++) {
            String w = parts[i].replaceAll("^[^\\p{L}\\p{N}]+|[^\\p{L}\\p{N}]+$", "");
            if (w.length() >= 2 && !w.startsWith("#")) {
                if (count > 0) out.append(' ');
                out.append(w);
                count++;
            }
        }
        return count >= 2 ? out.toString() : "";
    }

    private List<VideoModels.VideoItem> queryVideos(String table, int limit) {
        List<VideoModels.VideoItem> out = new ArrayList<VideoModels.VideoItem>();
        Cursor c = getReadableDatabase().rawQuery(
                "SELECT id, title, channel, channel_id, views_text, published_text, duration_text, "
                        + "thumbnail_url, avatar_url, is_live FROM " + table
                        + " ORDER BY updated_at DESC LIMIT " + Math.max(1, limit), null);
        try {
            while (c.moveToNext()) {
                out.add(new VideoModels.VideoItem(
                        c.getString(0), c.getString(1), c.getString(2), c.getString(3),
                        c.getString(4), c.getString(5), c.getString(6), c.getString(7),
                        c.getString(8), c.getInt(9) != 0));
            }
        } finally {
            c.close();
        }
        return out;
    }

    private static ContentValues toVideoValues(VideoModels.VideoItem v) {
        ContentValues cv = new ContentValues();
        cv.put("id", v.id);
        cv.put("title", v.title);
        cv.put("channel", v.channel);
        cv.put("channel_id", v.channelId);
        cv.put("views_text", v.viewsText);
        cv.put("published_text", v.publishedText);
        cv.put("duration_text", v.durationText);
        cv.put("thumbnail_url", v.thumbnailUrl);
        cv.put("avatar_url", v.channelAvatarUrl);
        cv.put("is_live", v.isLive ? 1 : 0);
        cv.put("updated_at", System.currentTimeMillis());
        return cv;
    }
}
