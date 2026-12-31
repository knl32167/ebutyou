package com.caygao.ebutyou.player;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;

import com.caygao.ebutyou.EbutYouApp;
import com.caygao.ebutyou.R;
import com.caygao.ebutyou.api.StreamSelector;
import com.caygao.ebutyou.api.VideoModels;
import com.caygao.ebutyou.ui.WatchActivity;

import java.util.List;

/**
 * Foreground audio playback service (API 10 -> API 36) with notification controls & WakeLock.
 */
public final class PlaybackService extends Service {
    public static final String ACTION_UPDATE = "com.caygao.ebutyou.ACTION_UPDATE";
    public static final String ACTION_TOGGLE = "com.caygao.ebutyou.ACTION_TOGGLE";
    public static final String ACTION_NEXT = "com.caygao.ebutyou.ACTION_NEXT";
    public static final String ACTION_STOP = "com.caygao.ebutyou.ACTION_STOP";
    public static final String ACTION_COMPLETED = "com.caygao.ebutyou.ACTION_COMPLETED";

    private static final int NOTIF_ID = 4101;
    private static final String CHANNEL_ID = "ebutyou_playback";

    private PowerManager.WakeLock wakeLock;

    @Override
    public void onCreate() {
        super.onCreate();
        ensureChannel();
        PowerManager pm = (PowerManager) getSystemService(Context.POWER_SERVICE);
        if (pm != null) {
            wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "EbutYou::Playback");
            wakeLock.setReferenceCounted(false);
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        final PlaybackEngine engine = EbutYouApp.get().getPlaybackEngine();
        String action = intent != null ? intent.getAction() : ACTION_UPDATE;

        if (ACTION_STOP.equals(action)) {
            releaseWakeLock();
            engine.stopAll();
            stopForeground(true);
            stopSelf();
            return START_NOT_STICKY;
        }
        if (ACTION_TOGGLE.equals(action)) {
            engine.togglePlayPause();
        } else if (ACTION_NEXT.equals(action)) {
            playNextFromQueue(engine);
        } else if (ACTION_COMPLETED.equals(action)) {
            if (EbutYouApp.get().getPrefs().isAutoplayNext()) {
                playNextFromQueue(engine);
            }
        }

        if (!engine.hasActiveMedia()) {
            releaseWakeLock();
            stopForeground(true);
            stopSelf();
            return START_NOT_STICKY;
        }

        if (engine.isPlaying() || engine.isPreparing()) {
            acquireWakeLock();
        } else {
            releaseWakeLock();
        }

        Notification notif = buildNotification(engine);
        startForeground(NOTIF_ID, notif);
        return START_NOT_STICKY;
    }

    private void playNextFromQueue(final PlaybackEngine engine) {
        final VideoModels.VideoItem next = engine.consumeNextVideo();
        if (next == null) return;
        engine.setPendingVideo(next);
        new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    VideoModels.VideoDetails details = EbutYouApp.get().getRepository().resolveVideoDetails(next);
                    EbutYouApp.get().getDb().recordWatch(details.video);
                    engine.setDetails(details);
                    VideoModels.StreamOption best = StreamSelector.selectBest(
                            details.streams, Build.VERSION.SDK_INT,
                            EbutYouApp.get().getPrefs().getDefaultQuality(),
                            engine.isAudioOnly());
                    if (best != null) {
                        engine.startStream(details.video, best, engine.isAudioOnly(), 0);
                    }
                } catch (Throwable ignored) {
                }
            }
        }, "EbutNextTrack").start();
    }

    @SuppressWarnings("deprecation")
    private Notification buildNotification(PlaybackEngine engine) {
        VideoModels.VideoItem v = engine.getCurrentVideo();
        String title = v != null ? v.title : "EbutYou";
        String text = (v != null ? v.channel : "") + (engine.isAudioOnly() ? " • Nghe nền" : "");
        if (text.startsWith(" • ")) text = text.substring(3);

        Intent openIntent = new Intent(this, WatchActivity.class);
        openIntent.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        PendingIntent contentPi = PendingIntent.getActivity(this, 0, openIntent, piFlags());

        PendingIntent togglePi = servicePi(1, ACTION_TOGGLE);
        PendingIntent nextPi = servicePi(2, ACTION_NEXT);
        PendingIntent stopPi = servicePi(3, ACTION_STOP);

        if (Build.VERSION.SDK_INT >= 16) {
            Notification.Builder b = (Build.VERSION.SDK_INT >= 26)
                    ? new Notification.Builder(this, CHANNEL_ID)
                    : new Notification.Builder(this);
            b.setSmallIcon(R.mipmap.ic_launcher)
                    .setContentTitle(title)
                    .setContentText(text)
                    .setContentIntent(contentPi)
                    .setOngoing(engine.isPlaying() || engine.isPreparing())
                    .addAction(engine.isPlaying() ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play,
                            engine.isPlaying() ? "Tạm dừng" : "Phát", togglePi)
                    .addAction(android.R.drawable.ic_media_next, "Tiếp", nextPi)
                    .addAction(android.R.drawable.ic_menu_close_clear_cancel, "Đóng", stopPi);
            return b.build();
        }
        // Android 2.3.3 (API 10) legacy notification
        Notification n = new Notification(R.mipmap.ic_launcher, title, System.currentTimeMillis());
        n.flags |= Notification.FLAG_ONGOING_EVENT;
        try {
            Notification.class.getMethod("setLatestEventInfo", Context.class, CharSequence.class, CharSequence.class, PendingIntent.class)
                    .invoke(n, this, title, text, contentPi);
        } catch (Throwable ignored) {
        }
        return n;
    }

    private PendingIntent servicePi(int reqCode, String action) {
        Intent i = new Intent(this, PlaybackService.class);
        i.setAction(action);
        return PendingIntent.getService(this, reqCode, i, piFlags());
    }

    private int piFlags() {
        int flags = PendingIntent.FLAG_UPDATE_CURRENT;
        if (Build.VERSION.SDK_INT >= 23) {
            flags |= PendingIntent.FLAG_IMMUTABLE;
        }
        return flags;
    }

    private void ensureChannel() {
        if (Build.VERSION.SDK_INT >= 26) {
            NotificationManager nm = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            if (nm != null && nm.getNotificationChannel(CHANNEL_ID) == null) {
                NotificationChannel ch = new NotificationChannel(CHANNEL_ID, "Phát media EbutYou", NotificationManager.IMPORTANCE_LOW);
                ch.setDescription("Điều khiển phát video và nghe nền");
                nm.createNotificationChannel(ch);
            }
        }
    }

    private void acquireWakeLock() {
        if (wakeLock != null && !wakeLock.isHeld()) {
            try { wakeLock.acquire(4 * 60 * 60 * 1000L); } catch (Throwable ignored) {}
        }
    }

    private void releaseWakeLock() {
        if (wakeLock != null && wakeLock.isHeld()) {
            try { wakeLock.release(); } catch (Throwable ignored) {}
        }
    }

    @Override
    public void onDestroy() {
        releaseWakeLock();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
