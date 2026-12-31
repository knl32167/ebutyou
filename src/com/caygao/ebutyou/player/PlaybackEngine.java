package com.caygao.ebutyou.player;

import android.annotation.TargetApi;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaPlayer;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.SurfaceHolder;

import com.caygao.ebutyou.api.VideoModels;
import com.caygao.ebutyou.net.HttpResponseData;
import com.caygao.ebutyou.net.HttpTransport;
import com.caygao.ebutyou.net.LocalRangeProxy;

import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Process-wide singleton playback engine wrapping MediaPlayer + LocalRangeProxy.
 * Features:
 *  - Generation counter (playGen) eliminating ghost 403/login errors & stale callbacks on video switch.
 *  - Synchronized Dual-MediaPlayer for adaptive H.264 HD (480p/720p/1080p) + M4A audio.
 *  - Safe detachSurfaceHolder(holder) so old Activities never detach the new video's Surface.
 *  - Separate persistent userQueue ("Danh sách đang phát") + relatedQueue ("Tiếp theo").
 */
public final class PlaybackEngine implements
        MediaPlayer.OnPreparedListener,
        MediaPlayer.OnCompletionListener,
        MediaPlayer.OnErrorListener,
        MediaPlayer.OnBufferingUpdateListener,
        MediaPlayer.OnVideoSizeChangedListener {

    private static final String TAG = "EbutPlayback";
    private static final long AV_SYNC_INTERVAL_MS = 600L;
    private static final int AV_SYNC_DRIFT_MS = 350;

    public interface Listener {
        void onStateChanged();
    }

    private final Context appContext;
    private final AudioManager audioManager;
    private final LocalRangeProxy proxy;
    private final Handler mainHandler;
    private final HttpTransport transport;
    private final List<Listener> listeners = new CopyOnWriteArrayList<Listener>();
    private final AtomicInteger playGen = new AtomicInteger(0);
    private final Set<String> failedStreamUrls = new HashSet<String>();

    private Object focusRequestApi26;
    private boolean hasAudioFocus = false;
    private boolean pausedByTransientFocusLoss = false;
    private int dualSilentTicks = 0;

    private final AudioManager.OnAudioFocusChangeListener focusListener =
            new AudioManager.OnAudioFocusChangeListener() {
                @Override
                public void onAudioFocusChange(int focusChange) {
                    if (focusChange == AudioManager.AUDIOFOCUS_LOSS) {
                        hasAudioFocus = false;
                        pausedByTransientFocusLoss = false;
                        if (playing) pause();
                    } else if (focusChange == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT) {
                        hasAudioFocus = false;
                        if (playing) {
                            pausedByTransientFocusLoss = true;
                            pause();
                        }
                    } else if (focusChange == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK) {
                        applyActiveAudioVolume(0.25f);
                    } else if (focusChange == AudioManager.AUDIOFOCUS_GAIN) {
                        hasAudioFocus = true;
                        applyActiveAudioVolume(1.0f);
                        if (pausedByTransientFocusLoss && prepared && !playing) {
                            pausedByTransientFocusLoss = false;
                            togglePlayPause();
                        }
                    }
                }
            };

    private final BroadcastReceiver audioRouteReceiver = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (intent == null || intent.getAction() == null) return;
            String action = intent.getAction();
            if (AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(action)) {
                if (playing) {
                    Log.i(TAG, "Audio becoming noisy (unplugged) -> pausing");
                    pause();
                }
            } else if (Intent.ACTION_HEADSET_PLUG.equals(action)) {
                int state = intent.getIntExtra("state", -1);
                if (state == 1 && prepared && playing) {
                    Log.i(TAG, "Wired headset plugged in -> re-routing AudioFocus & AudioTrack");
                    requestAudioFocus();
                    applyActiveAudioVolume(1.0f);
                    int cur = getCurrentPositionMs();
                    if (cur > 0) seekTo(cur);
                }
            }
        }
    };

    private MediaPlayer mediaPlayer;
    private MediaPlayer audioPlayer;
    private boolean dualMode = false;
    private boolean videoPrepared = false;
    private boolean audioPrepared = false;

    private SurfaceHolder currentSurface;
    private volatile boolean surfaceDetached = true;

    private VideoModels.VideoItem currentVideo;
    private VideoModels.VideoDetails currentDetails;
    private VideoModels.StreamOption currentStream;
    private final List<VideoModels.VideoItem> userQueue = new ArrayList<VideoModels.VideoItem>();
    private List<VideoModels.VideoItem> relatedQueue = new ArrayList<VideoModels.VideoItem>();

    private boolean audioOnly = false;
    private boolean preparing = false;
    private boolean prepared = false;
    private boolean playing = false;
    private int bufferPercent = 0;
    private int videoWidth = 0;
    private int videoHeight = 0;
    private String lastError = "";
    private int pendingSeekMs = -1;
    private int streamFallbackAttempt = 0;
    private volatile boolean preferProxyStreams = false;
    private volatile long startRequestedAtMs = 0L;

    private final Runnable prepareWatchdog = new Runnable() {
        @Override public void run() {
            if (preparing && !prepared) {
                Log.w(TAG, "prepareAsync timed out after 14s, triggering failover");
                onError(mediaPlayer != null ? mediaPlayer : audioPlayer, -1004, -110);
            }
        }
    };

    private final Runnable avSyncRunnable = new Runnable() {
        @Override public void run() {
            if (!dualMode || !playing || !prepared) return;
            MediaPlayer vp = mediaPlayer;
            MediaPlayer ap = audioPlayer;
            if (vp != null && ap != null && videoPrepared && audioPrepared) {
                try {
                    int aPos = ap.getCurrentPosition();
                    int vPos = vp.getCurrentPosition();
                    if (!ap.isPlaying() || (vPos > 2000 && aPos < 200)) {
                        dualSilentTicks++;
                        if (dualSilentTicks >= 4) {
                            dualSilentTicks = 0;
                            Log.w(TAG, "Silent dual-HD audio detected (v=" + vPos + "ms a=" + aPos + "ms) -> failover to progressive MP4");
                            onError(ap, -1010, -1);
                            return;
                        }
                    } else {
                        dualSilentTicks = 0;
                    }
                    if (!audioOnly && Math.abs(vPos - aPos) > AV_SYNC_DRIFT_MS) {
                        vp.seekTo(aPos);
                    }
                } catch (Throwable ignored) {
                }
            }
            mainHandler.postDelayed(this, AV_SYNC_INTERVAL_MS);
        }
    };

    public PlaybackEngine(Context appContext, HttpTransport transport) {
        this.appContext = appContext.getApplicationContext();
        this.audioManager = (AudioManager) this.appContext.getSystemService(Context.AUDIO_SERVICE);
        this.transport = transport;
        this.proxy = new LocalRangeProxy(transport);
        this.mainHandler = new Handler(Looper.getMainLooper());
        try {
            IntentFilter filter = new IntentFilter();
            filter.addAction(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
            filter.addAction(Intent.ACTION_HEADSET_PLUG);
            this.appContext.registerReceiver(audioRouteReceiver, filter);
        } catch (Throwable ignored) {
        }
    }

    private void requestAudioFocus() {
        if (audioManager == null) return;
        try {
            int res;
            if (Build.VERSION.SDK_INT >= 26) {
                res = Api26Audio.requestFocus(audioManager, focusListener, this);
            } else {
                res = audioManager.requestAudioFocus(
                        focusListener, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN);
            }
            hasAudioFocus = (res == AudioManager.AUDIOFOCUS_REQUEST_GRANTED);
        } catch (Throwable ignored) {
        }
    }

    private void abandonAudioFocus() {
        if (audioManager == null) return;
        try {
            if (Build.VERSION.SDK_INT >= 26) {
                Api26Audio.abandonFocus(audioManager, focusRequestApi26);
                focusRequestApi26 = null;
            } else {
                audioManager.abandonAudioFocus(focusListener);
            }
        } catch (Throwable ignored) {
        }
        hasAudioFocus = false;
        pausedByTransientFocusLoss = false;
    }

    private void applyAudioAttributes(MediaPlayer mp, boolean isAudioContent) {
        if (mp == null) return;
        try {
            if (Build.VERSION.SDK_INT >= 21) {
                Api21Audio.apply(mp, isAudioContent);
            } else {
                mp.setAudioStreamType(AudioManager.STREAM_MUSIC);
            }
        } catch (Throwable ignored) {
        }
    }

    private void applyActiveAudioVolume(float vol) {
        try {
            if (dualMode) {
                if (audioPlayer != null) audioPlayer.setVolume(vol, vol);
                if (mediaPlayer != null) mediaPlayer.setVolume(0f, 0f);
            } else if (mediaPlayer != null) {
                mediaPlayer.setVolume(vol, vol);
            }
        } catch (Throwable ignored) {
        }
    }

    @TargetApi(21)
    private static final class Api21Audio {
        static void apply(MediaPlayer mp, boolean isAudioContent) {
            AudioAttributes attrs = new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(isAudioContent ? AudioAttributes.CONTENT_TYPE_MUSIC : AudioAttributes.CONTENT_TYPE_MOVIE)
                    .build();
            mp.setAudioAttributes(attrs);
        }
    }

    @TargetApi(26)
    private static final class Api26Audio {
        static int requestFocus(AudioManager am, AudioManager.OnAudioFocusChangeListener listener, PlaybackEngine engine) {
            AudioAttributes attrs = new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build();
            AudioFocusRequest req = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(attrs)
                    .setWillPauseWhenDucked(false)
                    .setOnAudioFocusChangeListener(listener)
                    .build();
            engine.focusRequestApi26 = req;
            return am.requestAudioFocus(req);
        }

        static void abandonFocus(AudioManager am, Object reqObj) {
            if (reqObj instanceof AudioFocusRequest) {
                am.abandonAudioFocusRequest((AudioFocusRequest) reqObj);
            }
        }
    }

    public void addListener(Listener l) {
        if (l != null && !listeners.contains(l)) listeners.add(l);
    }

    public void removeListener(Listener l) {
        listeners.remove(l);
    }

    private void notifyChanged() {
        mainHandler.post(new Runnable() {
            @Override
            public void run() {
                for (Listener l : listeners) {
                    l.onStateChanged();
                }
            }
        });
    }

    public VideoModels.VideoItem getCurrentVideo() { return currentVideo; }
    public VideoModels.VideoDetails getCurrentDetails() { return currentDetails; }
    public VideoModels.StreamOption getCurrentStream() { return currentStream; }
    public boolean isAudioOnly() { return audioOnly; }
    public boolean isPreparing() { return preparing; }
    public boolean isPrepared() { return prepared; }
    public boolean isPlaying() { return playing; }
    public int getBufferPercent() { return bufferPercent; }
    public int getVideoWidth() { return videoWidth; }
    public int getVideoHeight() { return videoHeight; }
    public String getLastError() { return lastError; }
    public boolean hasActiveMedia() { return currentVideo != null; }
    public boolean prefersProxyStreams() { return preferProxyStreams; }

    // --- Play Queue API (persistent user queue + related fallback) ---
    public synchronized void addToQueue(VideoModels.VideoItem item) {
        if (item == null || item.id.length() == 0) return;
        removeById(userQueue, item.id);
        userQueue.add(item);
        notifyChanged();
    }

    public synchronized void addPlayNext(VideoModels.VideoItem item) {
        if (item == null || item.id.length() == 0) return;
        removeById(userQueue, item.id);
        userQueue.add(0, item);
        notifyChanged();
    }

    public synchronized void removeFromUserQueue(int index) {
        if (index >= 0 && index < userQueue.size()) {
            userQueue.remove(index);
            notifyChanged();
        }
    }

    public synchronized void clearUserQueue() {
        if (!userQueue.isEmpty()) {
            userQueue.clear();
            notifyChanged();
        }
    }

    public synchronized List<VideoModels.VideoItem> getUserQueue() {
        return new ArrayList<VideoModels.VideoItem>(userQueue);
    }

    public synchronized int getUserQueueSize() {
        return userQueue.size();
    }

    public synchronized List<VideoModels.VideoItem> getQueue() {
        List<VideoModels.VideoItem> out = new ArrayList<VideoModels.VideoItem>(userQueue);
        Set<String> seen = new HashSet<String>();
        for (int i = 0; i < out.size(); i++) seen.add(out.get(i).id);
        for (int i = 0; i < relatedQueue.size(); i++) {
            VideoModels.VideoItem r = relatedQueue.get(i);
            if (!seen.contains(r.id)) {
                out.add(r);
                seen.add(r.id);
            }
        }
        return out;
    }

    public synchronized VideoModels.VideoItem consumeNextVideo() {
        if (!userQueue.isEmpty()) {
            VideoModels.VideoItem next = userQueue.remove(0);
            notifyChanged();
            return next;
        }
        for (int i = 0; i < relatedQueue.size(); i++) {
            VideoModels.VideoItem r = relatedQueue.get(i);
            if (currentVideo == null || !r.id.equals(currentVideo.id)) {
                return r;
            }
        }
        return null;
    }

    private static void removeById(List<VideoModels.VideoItem> list, String id) {
        for (int i = list.size() - 1; i >= 0; i--) {
            if (id.equals(list.get(i).id)) list.remove(i);
        }
    }

    public int getCurrentPositionMs() {
        try {
            if (dualMode && audioPlayer != null && audioPrepared) {
                return audioPlayer.getCurrentPosition();
            }
            return (mediaPlayer != null && prepared) ? mediaPlayer.getCurrentPosition() : 0;
        } catch (Throwable t) {
            return 0;
        }
    }

    public int getDurationMs() {
        try {
            if (dualMode && audioPlayer != null && audioPrepared) {
                return audioPlayer.getDuration();
            }
            return (mediaPlayer != null && prepared) ? mediaPlayer.getDuration() : 0;
        } catch (Throwable t) {
            return 0;
        }
    }

    public void setAudioOnly(boolean audioOnly) {
        boolean prev = this.audioOnly;
        this.audioOnly = audioOnly;
        if (dualMode && audioPlayer != null && mediaPlayer != null && prepared) {
            if (audioOnly && !prev) {
                mainHandler.removeCallbacks(avSyncRunnable);
                try { if (mediaPlayer.isPlaying()) mediaPlayer.pause(); } catch (Throwable ignored) {}
                applySurface(mediaPlayer, null);
            } else if (!audioOnly && prev) {
                applySurface(mediaPlayer, currentSurface);
                try {
                    int pos = audioPlayer.getCurrentPosition();
                    mediaPlayer.seekTo(pos);
                    if (playing) {
                        mediaPlayer.start();
                        mainHandler.removeCallbacks(avSyncRunnable);
                        mainHandler.postDelayed(avSyncRunnable, AV_SYNC_INTERVAL_MS);
                    }
                } catch (Throwable ignored) {
                }
            }
        } else if (mediaPlayer != null) {
            applySurface(mediaPlayer, audioOnly ? null : currentSurface);
        }
        if (playing) {
            requestAudioFocus();
            applyActiveAudioVolume(1.0f);
        }
        notifyChanged();
    }

    public void setSurfaceHolder(SurfaceHolder holder) {
        if (holder == this.currentSurface && (holder == null || (mediaPlayer != null && !surfaceDetached))) {
            return;
        }
        this.currentSurface = holder;
        if (mediaPlayer != null && !audioOnly) {
            applySurface(mediaPlayer, holder);
        }
    }

    public void detachSurfaceHolder(SurfaceHolder holder) {
        if (holder != null && holder == this.currentSurface) {
            this.currentSurface = null;
            this.surfaceDetached = true;
            if (mediaPlayer != null) {
                applySurface(mediaPlayer, null);
            }
        }
    }

    private void applySurface(MediaPlayer mp, SurfaceHolder holder) {
        if (mp == null) return;
        try {
            if (Build.VERSION.SDK_INT >= 14) {
                if (holder != null && holder.getSurface() != null && holder.getSurface().isValid()) {
                    mp.setSurface(holder.getSurface());
                    surfaceDetached = false;
                } else {
                    mp.setSurface(null);
                    surfaceDetached = true;
                }
            } else {
                mp.setDisplay(holder);
                surfaceDetached = (holder == null);
            }
        } catch (Throwable ignored) {
        }
    }

    public synchronized void setDetails(VideoModels.VideoDetails details) {
        this.currentDetails = details;
        if (details != null) {
            this.currentVideo = details.video;
            this.relatedQueue = new ArrayList<VideoModels.VideoItem>(details.relatedVideos);
        }
        notifyChanged();
    }

    public synchronized void setPendingVideo(VideoModels.VideoItem video) {
        playGen.incrementAndGet();
        mainHandler.removeCallbacks(prepareWatchdog);
        mainHandler.removeCallbacks(avSyncRunnable);
        releaseMediaPlayerOnly();
        this.currentVideo = video;
        this.currentDetails = null;
        this.currentStream = null;
        this.lastError = "";
        this.preparing = true;
        this.prepared = false;
        this.playing = false;
        this.bufferPercent = 0;
        notifyChanged();
    }

    public synchronized void startOfflineMedia(
            final VideoModels.VideoItem video,
            final String localUriOrPath,
            final boolean audioOnlyMode) {
        final int gen = playGen.incrementAndGet();
        mainHandler.removeCallbacks(prepareWatchdog);
        mainHandler.removeCallbacks(avSyncRunnable);
        releaseMediaPlayerOnly();
        this.currentVideo = video;
        this.currentDetails = null;
        this.currentStream = new VideoModels.StreamOption(
                localUriOrPath, audioOnlyMode ? "audio/mp4" : "video/mp4",
                "Offline", 0, 0, 0, audioOnlyMode, false, "", "Offline");
        this.audioOnly = audioOnlyMode;
        this.dualMode = false;
        this.lastError = "";
        this.preparing = true;
        this.prepared = false;
        this.playing = false;
        this.bufferPercent = 100;
        notifyChanged();

        try {
            requestAudioFocus();
            final MediaPlayer mp = new MediaPlayer();
            this.mediaPlayer = mp;
            applyAudioAttributes(mp, audioOnlyMode);
            if (localUriOrPath.startsWith("content://") || localUriOrPath.startsWith("file://")) {
                mp.setDataSource(appContext, android.net.Uri.parse(localUriOrPath));
            } else {
                mp.setDataSource(localUriOrPath);
            }
            if (!audioOnlyMode && currentSurface != null) {
                applySurface(mp, currentSurface);
            }
            mp.setOnPreparedListener(new MediaPlayer.OnPreparedListener() {
                @Override public void onPrepared(MediaPlayer p) {
                    if (gen != playGen.get() || p != mediaPlayer) return;
                    preparing = false;
                    prepared = true;
                    applyActiveAudioVolume(1.0f);
                    p.start();
                    playing = true;
                    notifyChanged();
                }
            });
            mp.setOnErrorListener(new MediaPlayer.OnErrorListener() {
                @Override public boolean onError(MediaPlayer p, int what, int extra) {
                    if (gen != playGen.get() || p != mediaPlayer) return true;
                    preparing = false;
                    playing = false;
                    lastError = "Không phát được tệp offline (mã " + what + "/" + extra + ")";
                    notifyChanged();
                    return true;
                }
            });
            mp.setOnCompletionListener(new MediaPlayer.OnCompletionListener() {
                @Override public void onCompletion(MediaPlayer p) {
                    if (gen != playGen.get() || p != mediaPlayer) return;
                    playing = false;
                    notifyChanged();
                }
            });
            mp.prepareAsync();
        } catch (Throwable t) {
            preparing = false;
            playing = false;
            lastError = "Lỗi mở tệp offline: " + t.getMessage();
            notifyChanged();
        }
    }

    public synchronized void startStream(
            final VideoModels.VideoItem video,
            final VideoModels.StreamOption stream,
            final boolean audioOnlyMode,
            final int seekToMs) {
        final int gen = playGen.incrementAndGet();
        this.streamFallbackAttempt = 0;
        this.failedStreamUrls.clear();
        this.startRequestedAtMs = System.currentTimeMillis();
        VideoModels.StreamOption initial = stream;
        if (preferProxyStreams && stream != null && !stream.source.contains("-Proxy") && currentDetails != null) {
            for (int i = 0; i < currentDetails.streams.size(); i++) {
                VideoModels.StreamOption cand = currentDetails.streams.get(i);
                if (cand.isAudioOnly == audioOnlyMode
                        && cand.isAdaptivePair() == stream.isAdaptivePair()
                        && cand.source.contains("-Proxy")
                        && cand.itag == stream.itag) {
                    initial = cand;
                    Log.i(TAG, "Fast-path: skipping direct 403 probe, using cached " + cand.source);
                    break;
                }
            }
        }
        startStreamInternal(gen, video, initial, audioOnlyMode, seekToMs);
    }

    private synchronized void startStreamInternal(
            final int gen,
            final VideoModels.VideoItem video,
            final VideoModels.StreamOption stream,
            final boolean audioOnlyMode,
            final int seekToMs) {
        if (gen != playGen.get() || video == null || stream == null) return;
        mainHandler.removeCallbacks(prepareWatchdog);
        mainHandler.removeCallbacks(avSyncRunnable);
        releaseMediaPlayerOnly();

        this.currentVideo = video;
        this.currentStream = stream;
        this.audioOnly = audioOnlyMode;
        this.pendingSeekMs = seekToMs;
        this.lastError = "";
        this.preparing = true;
        this.prepared = false;
        this.playing = false;
        this.videoPrepared = false;
        this.audioPrepared = false;
        this.dualMode = stream.isAdaptivePair() && !audioOnlyMode;
        this.bufferPercent = 0;
        notifyChanged();

        new Thread(new Runnable() {
            @Override
            public void run() {
                prepareInternal(gen, stream, audioOnlyMode);
            }
        }, "EbutPlayerPrepare").start();
    }

    private void probeUrl(String url, Map<String, String> headers) throws IOException {
        HttpResponseData probe = null;
        try {
            Map<String, String> probeHdr = new HashMap<String, String>(headers);
            probeHdr.put("Range", "bytes=0-1");
            probe = transport.openStream("GET", url, probeHdr, null, 5000);
            if (probe.statusCode >= 400) {
                throw new IOException("Stream HTTP " + probe.statusCode);
            }
        } finally {
            HttpResponseData.safeClose(probe);
        }
    }

    private void prepareInternal(int gen, VideoModels.StreamOption stream, boolean audioOnlyMode) {
        if (gen != playGen.get()) return;
        final boolean useDual = stream.isAdaptivePair() && !audioOnlyMode;
        try {
            Map<String, String> headers = new HashMap<String, String>();
            if (stream.userAgent.length() > 0) {
                headers.put("User-Agent", stream.userAgent);
            }
            if (!stream.isHls) {
                probeUrl(stream.url, headers);
                if (useDual) {
                    probeUrl(stream.audioUrl, headers);
                }
            }
            if (gen != playGen.get()) return;

            String playVideoUrl = proxy.registerStream(stream.url, headers, stream.mimeType, stream.isHls);
            String playAudioUrl = useDual
                    ? proxy.registerStream(stream.audioUrl, headers, stream.audioMimeType, false)
                    : null;

            Log.i(TAG, "Starting " + (useDual ? "DUAL-HD " : "") + "stream via LocalRangeProxy: "
                    + stream.displayLabel() + " src=" + stream.source);

            synchronized (this) {
                if (gen != playGen.get()) return;
                this.currentStream = stream;
                this.dualMode = useDual;
                this.videoPrepared = false;
                this.audioPrepared = false;
                mainHandler.removeCallbacks(prepareWatchdog);
                mainHandler.removeCallbacks(avSyncRunnable);
                releaseMediaPlayerOnly();

                MediaPlayer mp = new MediaPlayer();
                mp.setOnPreparedListener(this);
                mp.setOnCompletionListener(this);
                mp.setOnErrorListener(this);
                mp.setOnBufferingUpdateListener(this);
                mp.setOnVideoSizeChangedListener(this);
                if (useDual) {
                    // Video-only player in dual-HD mode: DO NOT claim AudioAttributes / AudioTrack session!
                    mp.setVolume(0f, 0f);
                } else {
                    applyAudioAttributes(mp, audioOnlyMode);
                    mp.setVolume(1f, 1f);
                }
                if (!audioOnlyMode && currentSurface != null && currentSurface.getSurface() != null
                        && currentSurface.getSurface().isValid()) {
                    applySurface(mp, currentSurface);
                }
                mp.setDataSource(playVideoUrl);
                mediaPlayer = mp;

                if (useDual && playAudioUrl != null) {
                    MediaPlayer ap = new MediaPlayer();
                    applyAudioAttributes(ap, true);
                    ap.setVolume(1f, 1f);
                    ap.setOnPreparedListener(this);
                    ap.setOnCompletionListener(this);
                    ap.setOnErrorListener(this);
                    ap.setDataSource(playAudioUrl);
                    audioPlayer = ap;
                    ap.prepareAsync();
                }

                mp.prepareAsync();
                mainHandler.postDelayed(prepareWatchdog, 14000L);
            }
            ensureServiceRunning();
        } catch (Throwable t) {
            if (gen != playGen.get()) return;
            Log.w(TAG, "Prepare/probe failed (" + stream.source + " " + stream.displayLabel() + "): " + t.getMessage());
            failedStreamUrls.add(stream.url);
            if (streamFallbackAttempt < 5 && currentDetails != null && currentVideo != null) {
                VideoModels.StreamOption alt = findFallbackStream(
                        currentDetails.streams, audioOnlyMode, stream.isAdaptivePair(), stream.height, failedStreamUrls);
                if (alt != null) {
                    streamFallbackAttempt++;
                    Log.w(TAG, "Pre-flight failover #" + streamFallbackAttempt + " to " + alt.displayLabel() + " src=" + alt.source);
                    prepareInternal(gen, alt, audioOnlyMode);
                    return;
                }
            }
            synchronized (this) {
                if (gen != playGen.get()) return;
                preparing = false;
                prepared = false;
                playing = false;
                lastError = "Không mở được luồng phát (403/timeout). Video này có thể đang bị khóa hoặc cần đăng nhập.";
            }
            notifyChanged();
        }
    }

    @Override
    public void onPrepared(MediaPlayer mp) {
        synchronized (this) {
            if (mp == null || (mp != mediaPlayer && mp != audioPlayer)) return;
            if (dualMode) {
                if (mp == mediaPlayer) videoPrepared = true;
                if (mp == audioPlayer) audioPrepared = true;
                if (!videoPrepared || !audioPrepared) return;
            }
            mainHandler.removeCallbacks(prepareWatchdog);
            preparing = false;
            prepared = true;
            lastError = "";

            if (pendingSeekMs > 0) {
                try { if (mediaPlayer != null) mediaPlayer.seekTo(pendingSeekMs); } catch (Throwable ignored) {}
                try { if (audioPlayer != null) audioPlayer.seekTo(pendingSeekMs); } catch (Throwable ignored) {}
                pendingSeekMs = -1;
            }
            // Re-assert current Surface right before start so new video frames always render!
            if (!audioOnly && mediaPlayer != null && currentSurface != null
                    && currentSurface.getSurface() != null && currentSurface.getSurface().isValid()) {
                applySurface(mediaPlayer, currentSurface);
            }
            try {
                dualSilentTicks = 0;
                requestAudioFocus();
                if (dualMode && audioPlayer != null && mediaPlayer != null) {
                    audioPlayer.setVolume(1f, 1f);
                    mediaPlayer.setVolume(0f, 0f);
                    audioPlayer.start();
                    if (!audioOnly) mediaPlayer.start();
                    mainHandler.removeCallbacks(avSyncRunnable);
                    mainHandler.postDelayed(avSyncRunnable, AV_SYNC_INTERVAL_MS);
                } else if (mediaPlayer != null) {
                    mediaPlayer.setVolume(1f, 1f);
                    mediaPlayer.start();
                }
                playing = true;
                if (currentStream != null && currentStream.source.contains("-Proxy") && streamFallbackAttempt > 0) {
                    preferProxyStreams = true;
                }
                long elapsed = startRequestedAtMs > 0L ? (System.currentTimeMillis() - startRequestedAtMs) : 0L;
                Log.i(TAG, "Playback started: " + (currentVideo != null ? currentVideo.id : "")
                        + " dur=" + getDurationMs() + " startupMs=" + elapsed
                        + " focus=" + hasAudioFocus
                        + " src=" + (currentStream != null ? currentStream.source : "")
                        + " q=" + (currentStream != null ? currentStream.displayLabel() : "")
                        + (dualMode ? " [DUAL-HD]" : ""));
            } catch (Throwable t) {
                lastError = "Lỗi bắt đầu phát: " + t.getMessage();
                playing = false;
            }
        }
        ensureServiceRunning();
        notifyChanged();
    }

    @Override
    public void onCompletion(MediaPlayer mp) {
        if (dualMode) {
            if (mp != audioPlayer) return;
        } else {
            if (mp != mediaPlayer) return;
        }
        mainHandler.removeCallbacks(avSyncRunnable);
        playing = false;
        notifyChanged();
        Intent i = new Intent(appContext, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_COMPLETED);
        startServiceSafe(i);
    }

    @Override
    public boolean onError(MediaPlayer mp, int what, int extra) {
        final int gen;
        final VideoModels.VideoItem video;
        final VideoModels.StreamOption failedStream;
        synchronized (this) {
            if (mp != null && mp != mediaPlayer && mp != audioPlayer) return true;
            gen = playGen.get();
            video = currentVideo;
            failedStream = currentStream;
            Log.e(TAG, "MediaPlayer error what=" + what + " extra=" + extra
                    + (failedStream != null ? (" stream=" + failedStream.displayLabel() + " src=" + failedStream.source) : ""));
            if (failedStream != null) {
                failedStreamUrls.add(failedStream.url);
            }
            if (streamFallbackAttempt < 4 && currentDetails != null && video != null) {
                boolean wasAdaptive = failedStream != null && failedStream.isAdaptivePair();
                int failedHeight = failedStream != null ? failedStream.height : 0;
                // On real MediaPlayer/silent-audio error from adaptive HD, jump straight to progressive MP4!
                boolean preferAdaptive = !wasAdaptive;
                VideoModels.StreamOption alt = findFallbackStream(
                        currentDetails.streams, audioOnly, preferAdaptive, failedHeight, failedStreamUrls);
                if (alt != null) {
                    streamFallbackAttempt++;
                    int resumeMs = getCurrentPositionMs();
                    Log.w(TAG, "Stream failed (" + what + "/" + extra + "), auto-failing over #" + streamFallbackAttempt
                            + " to " + alt.displayLabel() + " src=" + alt.source);
                    startStreamInternal(gen, video, alt, audioOnly, resumeMs);
                    return true;
                }
            }
            mainHandler.removeCallbacks(prepareWatchdog);
            mainHandler.removeCallbacks(avSyncRunnable);
            preparing = false;
            prepared = false;
            playing = false;
            lastError = "Lỗi trình phát (mã " + what + "/" + extra + "). Thử đổi chất lượng 360p hoặc nguồn khác.";
        }
        notifyChanged();
        return true;
    }

    private static VideoModels.StreamOption findFallbackStream(
            List<VideoModels.StreamOption> streams,
            boolean wantAudioOnly,
            boolean preferAdaptiveNext,
            int targetHeight,
            Set<String> triedUrls) {
        VideoModels.StreamOption exactProxy = null;
        VideoModels.StreamOption bestSameProxy = null;
        VideoModels.StreamOption progFallback = null;
        VideoModels.StreamOption otherMatch = null;
        for (int i = 0; i < streams.size(); i++) {
            VideoModels.StreamOption s = streams.get(i);
            if (s.url.length() == 0 || triedUrls.contains(s.url)) continue;
            if (s.isAudioOnly != wantAudioOnly) continue;
            boolean isProxy = s.source.contains("-Proxy");
            if (!wantAudioOnly && !s.isAdaptivePair() && !s.isHls) {
                if (progFallback == null || (isProxy && !progFallback.source.contains("-Proxy"))) {
                    progFallback = s;
                }
            }
            if (isProxy && s.isAdaptivePair() == preferAdaptiveNext) {
                if (targetHeight > 0 && s.height == targetHeight && exactProxy == null) {
                    exactProxy = s;
                }
                if (bestSameProxy == null || s.height > bestSameProxy.height) {
                    bestSameProxy = s;
                }
            } else if (otherMatch == null) {
                otherMatch = s;
            }
        }
        if (exactProxy != null) return exactProxy;
        if (bestSameProxy != null) return bestSameProxy;
        if (progFallback != null) return progFallback;
        return otherMatch;
    }

    @Override
    public void onBufferingUpdate(MediaPlayer mp, int percent) {
        if (mp == mediaPlayer) this.bufferPercent = percent;
    }

    @Override
    public void onVideoSizeChanged(MediaPlayer mp, int width, int height) {
        if (mp != mediaPlayer) return;
        if (width > 0 && height > 0) {
            this.videoWidth = width;
            this.videoHeight = height;
            notifyChanged();
        }
    }

    public void togglePlayPause() {
        if (!prepared) return;
        try {
            if (playing) {
                mainHandler.removeCallbacks(avSyncRunnable);
                if (audioPlayer != null) audioPlayer.pause();
                if (mediaPlayer != null) mediaPlayer.pause();
                playing = false;
            } else {
                requestAudioFocus();
                applyActiveAudioVolume(1.0f);
                dualSilentTicks = 0;
                if (dualMode && audioPlayer != null && mediaPlayer != null) {
                    int pos = audioPlayer.getCurrentPosition();
                    audioPlayer.start();
                    if (!audioOnly) {
                        mediaPlayer.seekTo(pos);
                        mediaPlayer.start();
                        mainHandler.postDelayed(avSyncRunnable, AV_SYNC_INTERVAL_MS);
                    }
                } else if (mediaPlayer != null) {
                    mediaPlayer.start();
                }
                playing = true;
            }
            ensureServiceRunning();
            notifyChanged();
        } catch (Throwable ignored) {
        }
    }

    public void pause() {
        if (!prepared) return;
        try {
            mainHandler.removeCallbacks(avSyncRunnable);
            if (audioPlayer != null && audioPlayer.isPlaying()) audioPlayer.pause();
            if (mediaPlayer != null && mediaPlayer.isPlaying()) mediaPlayer.pause();
            playing = false;
            ensureServiceRunning();
            notifyChanged();
        } catch (Throwable ignored) {
        }
    }

    public void seekTo(int ms) {
        if (!prepared) return;
        dualSilentTicks = 0;
        int dur = getDurationMs();
        int clamped = Math.max(0, dur > 0 ? Math.min(ms, dur) : ms);
        try {
            if (audioPlayer != null) audioPlayer.seekTo(clamped);
            if (mediaPlayer != null && (!dualMode || !audioOnly)) mediaPlayer.seekTo(clamped);
        } catch (Throwable ignored) {
        }
    }

    public void seekBy(int deltaMs) {
        seekTo(getCurrentPositionMs() + deltaMs);
    }

    public synchronized void stopAll() {
        playGen.incrementAndGet();
        mainHandler.removeCallbacks(prepareWatchdog);
        mainHandler.removeCallbacks(avSyncRunnable);
        releaseMediaPlayerOnly();
        abandonAudioFocus();
        currentVideo = null;
        currentDetails = null;
        currentStream = null;
        preparing = false;
        prepared = false;
        playing = false;
        lastError = "";
        notifyChanged();
    }

    private void releaseMediaPlayerOnly() {
        if (mediaPlayer != null) {
            MediaPlayer old = mediaPlayer;
            mediaPlayer = null;
            applySurface(old, null);
            try { old.reset(); } catch (Throwable ignored) {}
            try { old.release(); } catch (Throwable ignored) {}
        }
        if (audioPlayer != null) {
            MediaPlayer oldA = audioPlayer;
            audioPlayer = null;
            try { oldA.reset(); } catch (Throwable ignored) {}
            try { oldA.release(); } catch (Throwable ignored) {}
        }
        dualMode = false;
        videoPrepared = false;
        audioPrepared = false;
    }

    private void ensureServiceRunning() {
        Intent i = new Intent(appContext, PlaybackService.class);
        i.setAction(PlaybackService.ACTION_UPDATE);
        startServiceSafe(i);
    }

    private void startServiceSafe(Intent intent) {
        try {
            if (Build.VERSION.SDK_INT >= 26 && (playing || preparing)) {
                appContext.startForegroundService(intent);
            } else {
                appContext.startService(intent);
            }
        } catch (Throwable ignored) {
        }
    }
}
