package com.caygao.ebutyou.download;

import android.annotation.TargetApi;
import android.app.Activity;
import android.app.AlertDialog;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.media.MediaScannerConnection;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.MediaStore;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.Toast;

import com.caygao.ebutyou.EbutYouApp;
import com.caygao.ebutyou.R;
import com.caygao.ebutyou.api.StreamSelector;
import com.caygao.ebutyou.api.VideoModels;
import com.caygao.ebutyou.data.AppPrefs;
import com.caygao.ebutyou.data.EbutDbHelper;
import com.caygao.ebutyou.net.HttpResponseData;
import com.caygao.ebutyou.net.HttpTransport;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Pure-Java built-in downloader (Video HD MP4 muxed losslessly on API 18+, progressive 360p MP4,
 * M4A/Opus audio) plus yt-dlp/ffmpeg command copy and external app handoff (Seal/YTDLnis/Termux).
 */
public final class MediaDownloadManager {
    private static final String CHANNEL_ID = "ebutyou_downloads";
    private static final AtomicInteger NOTIF_SEQ = new AtomicInteger(5200);
    private static final int IO_BUF = 32 * 1024;

    private MediaDownloadManager() {}

    public static String buildTargetRelPath(
            String customDir,
            String playlistName,
            boolean groupByPlaylist,
            boolean isAudio) {
        String base = (customDir == null || customDir.trim().length() == 0)
                ? (isAudio ? (Environment.DIRECTORY_MUSIC + "/EbutYou") : (Environment.DIRECTORY_DOWNLOADS + "/EbutYou"))
                : customDir.trim().replace('\\', '/');
        while (base.startsWith("/")) base = base.substring(1);
        while (base.endsWith("/")) base = base.substring(0, base.length() - 1);
        if (base.length() == 0) {
            base = isAudio ? "Music/EbutYou" : "Download/EbutYou";
        }
        if (groupByPlaylist && playlistName != null && playlistName.trim().length() > 0) {
            return base + "/" + sanitizeFileName(playlistName.trim());
        }
        return base;
    }

    public static String buildFileName(String title, String suffix, String ext, int episodeIndex) {
        String prefix = episodeIndex >= 1
                ? String.format(Locale.US, "%02d - ", episodeIndex)
                : "";
        return prefix + sanitizeFileName(title) + (suffix == null ? "" : suffix) + (ext == null ? "" : ext);
    }

    public static void showDownloadDialog(
            final Activity activity,
            final VideoModels.VideoItem video,
            final VideoModels.VideoDetails existingDetails) {
        showDownloadDialog(activity, video, existingDetails, "");
    }

    public static void showDownloadDialog(
            final Activity activity,
            final VideoModels.VideoItem video,
            final VideoModels.VideoDetails existingDetails,
            final String defaultPlaylistName) {
        if (activity == null || video == null) return;
        if (existingDetails != null && !existingDetails.streams.isEmpty()
                && video.id.equals(existingDetails.video.id)) {
            openChooser(activity, video, existingDetails, defaultPlaylistName);
            return;
        }
        Toast.makeText(activity, "Đang lấy danh sách tải về...", Toast.LENGTH_SHORT).show();
        new Thread(new Runnable() {
            @Override
            public void run() {
                VideoModels.VideoDetails resolved = null;
                try {
                    resolved = EbutYouApp.get().getRepository().resolveVideoDetails(video);
                } catch (Throwable ignored) {
                }
                final VideoModels.VideoDetails finalDetails = resolved;
                activity.runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        if (activity.isFinishing()) return;
                        openChooser(activity, video, finalDetails, defaultPlaylistName);
                    }
                });
            }
        }, "EbutDlResolve").start();
    }

    public static void showPlaylistDownloadDialog(
            final Activity activity,
            final String playlistTitle,
            final List<VideoModels.VideoItem> items) {
        if (activity == null || items == null || items.isEmpty()) return;
        final String[] labels = new String[]{
                "Video 720p HD (MP4 — gôm thư mục playlist)",
                "Video 480p HD (MP4 — gôm thư mục playlist)",
                "Video 360p (MP4 nhanh — gôm thư mục playlist)",
                "Audio M4A (gôm thư mục playlist)",
                "Audio Opus (nhẹ — gôm thư mục playlist)"
        };
        new AlertDialog.Builder(activity)
                .setTitle("Tải cả playlist: " + playlistTitle + " (" + items.size() + " tập)")
                .setItems(labels, new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, final int which) {
                        final Context appCtx = activity.getApplicationContext();
                        Toast.makeText(activity,
                                "Bắt đầu tải " + items.size() + " tập vào thư mục '" + sanitizeFileName(playlistTitle) + "'",
                                Toast.LENGTH_LONG).show();
                        new Thread(new Runnable() {
                            @Override public void run() {
                                for (int i = 0; i < items.size(); i++) {
                                    VideoModels.VideoItem v = items.get(i);
                                    try {
                                        VideoModels.VideoDetails d = EbutYouApp.get().getRepository().resolveVideoDetails(v);
                                        VideoModels.StreamOption chosen = pickForBatch(d.streams, which);
                                        if (chosen != null) {
                                            executeDownloadSync(appCtx, v, chosen, d, playlistTitle, true, i + 1);
                                        }
                                    } catch (Throwable ignored) {
                                    }
                                }
                            }
                        }, "EbutPlaylistDl").start();
                    }
                })
                .setNegativeButton("Đóng", null)
                .show();
    }

    private static VideoModels.StreamOption pickForBatch(List<VideoModels.StreamOption> streams, int which) {
        if (streams == null || streams.isEmpty()) return null;
        if (which == 3) {
            return findAudio(streams, false);
        } else if (which == 4) {
            return findAudio(streams, true);
        } else if (which == 2) {
            for (int i = 0; i < streams.size(); i++) {
                VideoModels.StreamOption s = streams.get(i);
                if (!s.isAudioOnly && !s.isHls && !s.isAdaptivePair() && s.itag == 18) return s;
            }
        }
        int targetH = which == 0 ? 720 : (which == 1 ? 480 : 360);
        VideoModels.StreamOption best = null;
        for (int i = 0; i < streams.size(); i++) {
            VideoModels.StreamOption s = streams.get(i);
            if (!s.isAudioOnly && !s.isHls && s.isAdaptivePair() && Build.VERSION.SDK_INT >= 18) {
                if (s.height == targetH) return s;
                if (s.height <= targetH && (best == null || s.height > best.height)) best = s;
            }
        }
        if (best != null) return best;
        for (int i = 0; i < streams.size(); i++) {
            VideoModels.StreamOption s = streams.get(i);
            if (!s.isAudioOnly && !s.isHls) return s;
        }
        return streams.get(0);
    }

    private static VideoModels.StreamOption findAudio(List<VideoModels.StreamOption> streams, boolean wantOpus) {
        VideoModels.StreamOption best = null;
        for (int i = 0; i < streams.size(); i++) {
            VideoModels.StreamOption s = streams.get(i);
            if (!s.isAudioOnly || s.isHls) continue;
            String m = s.mimeType.toLowerCase(Locale.US);
            boolean match = wantOpus ? (m.contains("webm") || m.contains("opus")) : m.contains("mp4");
            if (match && (best == null || s.bitrate > best.bitrate)) best = s;
        }
        if (best != null) return best;
        for (int i = 0; i < streams.size(); i++) {
            if (streams.get(i).isAudioOnly) return streams.get(i);
        }
        return null;
    }

    private static void openChooser(
            final Activity activity,
            final VideoModels.VideoItem video,
            final VideoModels.VideoDetails details,
            final String defaultPlaylistName) {
        final List<String> labels = new ArrayList<String>();
        final List<VideoModels.StreamOption> options = new ArrayList<VideoModels.StreamOption>();

        if (details != null && !details.streams.isEmpty()) {
            boolean preferProxy = EbutYouApp.get().getPlaybackEngine().prefersProxyStreams();
            List<VideoModels.StreamOption> deduped =
                    StreamSelector.dedupeForPicker(details.streams, Build.VERSION.SDK_INT, preferProxy);
            for (int i = 0; i < deduped.size(); i++) {
                VideoModels.StreamOption s = deduped.get(i);
                if (s.isHls) continue;
                if (s.isAdaptivePair()) {
                    if (Build.VERSION.SDK_INT < 18) continue;
                    String h = s.height > 0 ? (s.height + "p HD") : s.qualityLabel;
                    labels.add("Tải Video " + h + " (MP4)");
                    options.add(s);
                } else if (s.isAudioOnly) {
                    labels.add("Tải " + s.displayLabel());
                    options.add(s);
                } else {
                    String q = s.height > 0 ? (s.height + "p") : (s.qualityLabel.length() > 0 ? s.qualityLabel : "MP4");
                    labels.add("Tải Video " + q + " (MP4)");
                    options.add(s);
                }
            }
        }

        final int idxCmdMp4 = labels.size();
        labels.add("Sao chép lệnh yt-dlp + ffmpeg (MP4)");
        final int idxCmdMp3 = labels.size();
        labels.add("Sao chép lệnh yt-dlp + ffmpeg (MP3)");
        final int idxShareExt = labels.size();
        labels.add("Gửi sang app tải ngoài (Seal / YTDLnis / Termux...)");

        final AppPrefs prefs = EbutYouApp.get().getPrefs();
        final LinearLayout header = new LinearLayout(activity);
        header.setOrientation(LinearLayout.VERTICAL);
        int pad = (int) (activity.getResources().getDisplayMetrics().density * 14f);
        header.setPadding(pad, pad / 2, pad, pad / 2);
        final CheckBox groupCb = new CheckBox(activity);
        groupCb.setText("Gôm vào thư mục playlist");
        groupCb.setChecked(prefs.isGroupByPlaylist());
        header.addView(groupCb);
        final EditText plInput = new EditText(activity);
        plInput.setHint("Tên thư mục / Playlist (tuỳ chọn, VD: Tây Du Ký)");
        plInput.setSingleLine(true);
        if (defaultPlaylistName != null && defaultPlaylistName.trim().length() > 0) {
            plInput.setText(defaultPlaylistName.trim());
        }
        header.addView(plInput);

        final String[] items = labels.toArray(new String[labels.size()]);
        new AlertDialog.Builder(activity)
                .setTitle("Tải về: " + video.title)
                .setCustomTitle(header)
                .setItems(items, new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface dialog, int which) {
                        String ytUrl = "https://youtu.be/" + video.id;
                        if (which < options.size()) {
                            startDownload(activity.getApplicationContext(), video, options.get(which), details,
                                    plInput.getText().toString().trim(), groupCb.isChecked(), 0);
                        } else if (which == idxCmdMp4) {
                            copyText(activity, "yt-dlp -f \"bv*+ba/b\" --merge-output-format mp4 " + ytUrl,
                                    "Đã sao chép lệnh yt-dlp MP4");
                        } else if (which == idxCmdMp3) {
                            copyText(activity, "yt-dlp -x --audio-format mp3 " + ytUrl,
                                    "Đã sao chép lệnh yt-dlp MP3");
                        } else if (which == idxShareExt) {
                            try {
                                Intent send = new Intent(Intent.ACTION_SEND);
                                send.setType("text/plain");
                                send.putExtra(Intent.EXTRA_SUBJECT, video.title);
                                send.putExtra(Intent.EXTRA_TEXT, ytUrl);
                                activity.startActivity(Intent.createChooser(send, "Gửi tới ứng dụng tải về"));
                            } catch (Throwable t) {
                                Toast.makeText(activity, "Không mở được menu chia sẻ", Toast.LENGTH_SHORT).show();
                            }
                        }
                    }
                })
                .setNegativeButton("Đóng", null)
                .show();
    }

    private static void startDownload(
            final Context ctx,
            final VideoModels.VideoItem video,
            final VideoModels.StreamOption chosen,
            final VideoModels.VideoDetails details,
            final String playlistName,
            final boolean groupByPlaylist,
            final int episodeIndex) {
        final String label = chosen.isAudioOnly
                ? (chosen.mimeType.toLowerCase(Locale.US).contains("webm") ? "Audio Opus" : "Audio M4A")
                : (chosen.height > 0 ? (chosen.height + "p") : "MP4");
        Toast.makeText(ctx, "Bắt đầu tải: " + video.title + " (" + label + ")", Toast.LENGTH_SHORT).show();
        new Thread(new Runnable() {
            @Override public void run() {
                executeDownloadSync(ctx, video, chosen, details, playlistName, groupByPlaylist, episodeIndex);
            }
        }, "EbutDownloadWorker").start();
    }

    private static void executeDownloadSync(
            Context ctx,
            VideoModels.VideoItem video,
            VideoModels.StreamOption chosen,
            VideoModels.VideoDetails details,
            String playlistName,
            boolean groupByPlaylist,
            int episodeIndex) {
        final int notifId = NOTIF_SEQ.incrementAndGet();
        final NotificationManager nm = (NotificationManager) ctx.getSystemService(Context.NOTIFICATION_SERVICE);
        ensureChannel(nm);

        final boolean isAudio = chosen.isAudioOnly;
        final String ext = isAudio
                ? (chosen.mimeType.toLowerCase(Locale.US).contains("webm") ? ".webm" : ".m4a")
                : ".mp4";
        final String suffix = isAudio ? "_audio" : (chosen.height > 0 ? ("_" + chosen.height + "p") : "");
        final String fileName = buildFileName(video.title, suffix, ext, episodeIndex);
        final String mime = isAudio
                ? (ext.equals(".webm") ? "audio/webm" : "audio/mp4")
                : "video/mp4";
        final String relDir = buildTargetRelPath(
                EbutYouApp.get().getPrefs().getDownloadDir(), playlistName, groupByPlaylist, isAudio);

        notifyProgress(ctx, nm, notifId, fileName, "Đang chuẩn bị...", 0, true);

        File cacheDir = ctx.getCacheDir();
        File tmpVideo = new File(cacheDir, "eb_dl_v_" + notifId + ".tmp");
        File tmpAudio = new File(cacheDir, "eb_dl_a_" + notifId + ".tmp");
        File tmpOut = new File(cacheDir, "eb_dl_out_" + notifId + ext);
        try {
            HttpTransport http = com.caygao.ebutyou.net.HttpClientRouter.get();
            String proxyVideoUrl = findProxyUrl(details, chosen.itag, chosen.isAudioOnly, chosen.isAdaptivePair(), false);
            String proxyAudioUrl = findProxyUrl(details, chosen.audioItag, true, false, true);

            if (chosen.isAdaptivePair()) {
                downloadToFileWithFallback(ctx, nm, notifId, fileName, "Tải video (1/2)",
                        http, chosen.url, proxyVideoUrl, chosen.userAgent, tmpVideo, 0, 75);
                downloadToFileWithFallback(ctx, nm, notifId, fileName, "Tải audio (2/2)",
                        http, chosen.audioUrl, proxyAudioUrl, chosen.userAgent, tmpAudio, 75, 92);
                notifyProgress(ctx, nm, notifId, fileName, "Đang ghép HD MP4...", 95, true);
                Mp4TrackMuxer.muxVideoAndAudio(tmpVideo, tmpAudio, tmpOut);
            } else {
                downloadToFileWithFallback(ctx, nm, notifId, fileName, "Đang tải",
                        http, chosen.url, proxyVideoUrl, chosen.userAgent, tmpOut, 0, 98);
            }

            SavedFile saved = saveOutputFile(ctx, tmpOut, relDir, fileName, mime, isAudio);
            String qLabel = isAudio
                    ? (ext.equals(".webm") ? "Audio Opus" : "Audio M4A")
                    : (chosen.height > 0 ? (chosen.height + "p" + (chosen.isAdaptivePair() ? " HD" : "")) : "MP4");
            EbutYouApp.get().getDb().recordDownload(new EbutDbHelper.DownloadedItem(
                    "dm_" + System.currentTimeMillis() + "_" + notifId,
                    video.id, video.title, video.channel,
                    isAudio ? "audio" : "video",
                    qLabel,
                    groupByPlaylist ? (playlistName == null ? "" : playlistName.trim()) : "",
                    saved.playableUri,
                    saved.sizeBytes,
                    System.currentTimeMillis()));
            notifyDone(ctx, nm, notifId, "Đã tải xong", fileName + " → " + saved.displayPath);
        } catch (Throwable t) {
            notifyDone(ctx, nm, notifId, "Tải thất bại", fileName + ": " + t.getMessage());
        } finally {
            safeDelete(tmpVideo);
            safeDelete(tmpAudio);
            safeDelete(tmpOut);
        }
    }

    private static final class SavedFile {
        final String displayPath;
        final String playableUri;
        final long sizeBytes;
        SavedFile(String displayPath, String playableUri, long sizeBytes) {
            this.displayPath = displayPath;
            this.playableUri = playableUri;
            this.sizeBytes = sizeBytes;
        }
    }

    private static String findProxyUrl(
            VideoModels.VideoDetails details,
            int itag,
            boolean isAudioOnly,
            boolean isAdaptive,
            boolean matchAudioField) {
        if (details == null || itag <= 0) return "";
        for (int i = 0; i < details.streams.size(); i++) {
            VideoModels.StreamOption s = details.streams.get(i);
            if (!s.source.contains("-Proxy")) continue;
            if (matchAudioField) {
                if (s.isAudioOnly && s.itag == itag) return s.url;
            } else if (s.itag == itag && s.isAudioOnly == isAudioOnly && s.isAdaptivePair() == isAdaptive) {
                return s.url;
            }
        }
        return "";
    }

    private static void downloadToFileWithFallback(
            Context ctx,
            NotificationManager nm,
            int notifId,
            String title,
            String stage,
            HttpTransport http,
            String primaryUrl,
            String fallbackUrl,
            String ua,
            File dest,
            int pctStart,
            int pctEnd) throws IOException {
        try {
            downloadStreamToFile(ctx, nm, notifId, title, stage, http, primaryUrl, ua, dest, pctStart, pctEnd);
        } catch (IOException firstErr) {
            if (fallbackUrl != null && fallbackUrl.length() > 0 && !fallbackUrl.equals(primaryUrl)) {
                downloadStreamToFile(ctx, nm, notifId, title, stage + " (proxy)", http, fallbackUrl, ua, dest, pctStart, pctEnd);
            } else {
                throw firstErr;
            }
        }
    }

    private static void downloadStreamToFile(
            Context ctx,
            NotificationManager nm,
            int notifId,
            String title,
            String stage,
            HttpTransport http,
            String url,
            String ua,
            File dest,
            int pctStart,
            int pctEnd) throws IOException {
        Map<String, String> hdr = new HashMap<String, String>();
        if (ua != null && ua.length() > 0) hdr.put("User-Agent", ua);
        hdr.put("Accept-Encoding", "identity");

        HttpResponseData resp = null;
        OutputStream out = null;
        try {
            resp = http.openStream("GET", url, hdr, null, 20000);
            if (resp.statusCode >= 400) {
                throw new IOException("HTTP " + resp.statusCode);
            }
            long total = -1L;
            String cl = resp.getHeader("Content-Length");
            if (cl != null && cl.length() > 0) {
                try { total = Long.parseLong(cl.trim()); } catch (Throwable ignored) {}
            }
            InputStream in = resp.bodyStream;
            out = new FileOutputStream(dest);
            byte[] buf = new byte[IO_BUF];
            long read = 0L;
            long lastNotify = 0L;
            int n;
            while ((n = in.read(buf)) != -1) {
                out.write(buf, 0, n);
                read += n;
                long now = System.currentTimeMillis();
                if (now - lastNotify > 450L) {
                    lastNotify = now;
                    int pct = total > 0
                            ? pctStart + (int) (((pctEnd - pctStart) * read) / total)
                            : pctStart;
                    String text = stage + (total > 0 ? (" " + pct + "%") : (" " + (read / 1024) + " KB"));
                    notifyProgress(ctx, nm, notifId, title, text, pct, total <= 0);
                }
            }
            out.flush();
        } finally {
            if (out != null) try { out.close(); } catch (Throwable ignored) {}
            HttpResponseData.safeClose(resp);
        }
    }

    private static SavedFile saveOutputFile(
            Context ctx,
            File src,
            String relDir,
            String fileName,
            String mime,
            boolean isAudio) throws IOException {
        if (Build.VERSION.SDK_INT >= 29) {
            return Api29Saver.save(ctx, src, relDir, fileName, mime, isAudio);
        }
        File extRoot = Environment.getExternalStorageDirectory();
        File dir = new File(extRoot, relDir);
        if (!dir.exists() && !dir.mkdirs()) {
            String dirType = isAudio ? Environment.DIRECTORY_MUSIC : Environment.DIRECTORY_DOWNLOADS;
            File extFiles = ctx.getExternalFilesDir(dirType);
            dir = new File(extFiles != null ? extFiles : ctx.getFilesDir(), "EbutYou");
            dir.mkdirs();
        }
        File target = uniqueFile(dir, fileName);
        copyFile(src, target);
        try {
            MediaScannerConnection.scanFile(ctx, new String[]{target.getAbsolutePath()}, new String[]{mime}, null);
        } catch (Throwable ignored) {
        }
        return new SavedFile(relDir + "/" + target.getName(), target.getAbsolutePath(), target.length());
    }

    @TargetApi(29)
    private static final class Api29Saver {
        static SavedFile save(Context ctx, File src, String relDir, String fileName, String mime, boolean isAudio) throws IOException {
            ContentResolver cr = ctx.getContentResolver();
            String low = relDir.toLowerCase(Locale.US);
            Uri collection;
            String normalizedRel = relDir;
            if (isAudio || low.startsWith("music/") || low.equals("music")) {
                collection = MediaStore.Audio.Media.EXTERNAL_CONTENT_URI;
                if (!low.startsWith("music")) normalizedRel = Environment.DIRECTORY_MUSIC + "/EbutYou";
            } else if (low.startsWith("movies/") || low.equals("movies")) {
                collection = MediaStore.Video.Media.EXTERNAL_CONTENT_URI;
            } else {
                collection = MediaStore.Downloads.EXTERNAL_CONTENT_URI;
                if (!low.startsWith("download")) normalizedRel = Environment.DIRECTORY_DOWNLOADS + "/EbutYou";
            }

            ContentValues cv = new ContentValues();
            cv.put(MediaStore.MediaColumns.DISPLAY_NAME, fileName);
            cv.put(MediaStore.MediaColumns.MIME_TYPE, mime);
            cv.put(MediaStore.MediaColumns.RELATIVE_PATH, normalizedRel);
            cv.put(MediaStore.MediaColumns.IS_PENDING, 1);

            Uri uri = cr.insert(collection, cv);
            if (uri == null) {
                throw new IOException("Không tạo được tệp trong MediaStore");
            }
            long sz = src.length();
            OutputStream out = null;
            InputStream in = null;
            try {
                out = cr.openOutputStream(uri);
                if (out == null) throw new IOException("Không mở được stream ghi MediaStore");
                in = new FileInputStream(src);
                byte[] buf = new byte[IO_BUF];
                int n;
                while ((n = in.read(buf)) != -1) out.write(buf, 0, n);
                out.flush();
            } catch (IOException e) {
                try { cr.delete(uri, null, null); } catch (Throwable ignored) {}
                throw e;
            } finally {
                if (in != null) try { in.close(); } catch (Throwable ignored) {}
                if (out != null) try { out.close(); } catch (Throwable ignored) {}
            }
            ContentValues done = new ContentValues();
            done.put(MediaStore.MediaColumns.IS_PENDING, 0);
            cr.update(uri, done, null, null);
            return new SavedFile(normalizedRel + "/" + fileName, uri.toString(), sz);
        }
    }

    private static File uniqueFile(File dir, String name) {
        File f = new File(dir, name);
        if (!f.exists()) return f;
        int dot = name.lastIndexOf('.');
        String base = dot > 0 ? name.substring(0, dot) : name;
        String ext = dot > 0 ? name.substring(dot) : "";
        for (int i = 1; i < 100; i++) {
            File cand = new File(dir, base + " (" + i + ")" + ext);
            if (!cand.exists()) return cand;
        }
        return new File(dir, base + "_" + System.currentTimeMillis() + ext);
    }

    private static void copyFile(File src, File dst) throws IOException {
        InputStream in = new FileInputStream(src);
        OutputStream out = new FileOutputStream(dst);
        try {
            byte[] buf = new byte[IO_BUF];
            int n;
            while ((n = in.read(buf)) != -1) out.write(buf, 0, n);
            out.flush();
        } finally {
            try { in.close(); } catch (Throwable ignored) {}
            try { out.close(); } catch (Throwable ignored) {}
        }
    }

    private static String sanitizeFileName(String raw) {
        if (raw == null || raw.trim().length() == 0) return "ebutyou_media";
        String cleaned = raw.trim().replaceAll("[\\\\/:*?\"<>|\\r\\n\\t]+", "_");
        cleaned = cleaned.replaceAll("\\s+", " ").trim();
        if (cleaned.length() > 75) cleaned = cleaned.substring(0, 75).trim();
        return cleaned.length() > 0 ? cleaned : "ebutyou_media";
    }

    private static void safeDelete(File f) {
        if (f != null && f.exists()) {
            try { f.delete(); } catch (Throwable ignored) {}
        }
    }

    @SuppressWarnings("deprecation")
    private static void copyText(Context ctx, String text, String toast) {
        try {
            if (Build.VERSION.SDK_INT >= 11) {
                ClipboardManager cm = (ClipboardManager) ctx.getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null) cm.setPrimaryClip(ClipData.newPlainText("EbutYou", text));
            } else {
                android.text.ClipboardManager cm = (android.text.ClipboardManager) ctx.getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null) cm.setText(text);
            }
            Toast.makeText(ctx, toast, Toast.LENGTH_SHORT).show();
        } catch (Throwable ignored) {
        }
    }

    private static void ensureChannel(NotificationManager nm) {
        if (nm != null && Build.VERSION.SDK_INT >= 26) {
            if (nm.getNotificationChannel(CHANNEL_ID) == null) {
                NotificationChannel ch = new NotificationChannel(CHANNEL_ID, "Tải xuống EbutYou", NotificationManager.IMPORTANCE_LOW);
                ch.setDescription("Tiến trình tải video và nhạc");
                nm.createNotificationChannel(ch);
            }
        }
    }

    @SuppressWarnings("deprecation")
    private static void notifyProgress(Context ctx, NotificationManager nm, int id, String title, String text, int pct, boolean indet) {
        if (nm == null) return;
        try {
            if (Build.VERSION.SDK_INT >= 16) {
                Notification.Builder b = (Build.VERSION.SDK_INT >= 26)
                        ? new Notification.Builder(ctx, CHANNEL_ID)
                        : new Notification.Builder(ctx);
                b.setSmallIcon(R.mipmap.ic_launcher)
                        .setContentTitle(title)
                        .setContentText(text)
                        .setOngoing(true)
                        .setProgress(100, Math.max(0, Math.min(100, pct)), indet);
                nm.notify(id, b.build());
            }
        } catch (Throwable ignored) {
        }
    }

    @SuppressWarnings("deprecation")
    private static void notifyDone(Context ctx, NotificationManager nm, int id, String title, String text) {
        if (nm == null) return;
        try {
            if (Build.VERSION.SDK_INT >= 16) {
                Notification.Builder b = (Build.VERSION.SDK_INT >= 26)
                        ? new Notification.Builder(ctx, CHANNEL_ID)
                        : new Notification.Builder(ctx);
                b.setSmallIcon(R.mipmap.ic_launcher)
                        .setContentTitle(title)
                        .setContentText(text)
                        .setAutoCancel(true);
                nm.notify(id, b.build());
            }
        } catch (Throwable ignored) {
        }
    }
}
