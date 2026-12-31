package com.caygao.ebutyou;

import android.app.Application;

import com.caygao.ebutyou.api.MediaRepository;
import com.caygao.ebutyou.data.AppPrefs;
import com.caygao.ebutyou.data.EbutDbHelper;
import com.caygao.ebutyou.data.ImageLoader;
import com.caygao.ebutyou.net.HttpClientRouter;
import com.caygao.ebutyou.player.PlaybackEngine;

/**
 * Application singleton wiring shared preferences, SQLite, HTTP router, image cache, and playback engine.
 */
public final class EbutYouApp extends Application {
    private static EbutYouApp sInstance;

    private AppPrefs prefs;
    private EbutDbHelper db;
    private MediaRepository repository;
    private ImageLoader imageLoader;
    private PlaybackEngine playbackEngine;

    @Override
    public void onCreate() {
        super.onCreate();
        sInstance = this;
        prefs = new AppPrefs(this);
        HttpClientRouter.setForceLegacyTls(prefs.isForceLegacyTls());

        db = new EbutDbHelper(this);
        repository = new MediaRepository(HttpClientRouter.get());
        repository.setAuthCookie(prefs.getAuthCookie());
        repository.setCustomMirrorUrl(prefs.getCustomMirrorUrl());
        repository.getMirrorPool().refreshFromDirectoryAsync(HttpClientRouter.get());

        imageLoader = new ImageLoader(HttpClientRouter.get());
        playbackEngine = new PlaybackEngine(this, HttpClientRouter.get());
    }

    public static EbutYouApp get() {
        return sInstance;
    }

    public AppPrefs getPrefs() {
        return prefs;
    }

    public EbutDbHelper getDb() {
        return db;
    }

    public MediaRepository getRepository() {
        return repository;
    }

    public ImageLoader getImageLoader() {
        return imageLoader;
    }

    public PlaybackEngine getPlaybackEngine() {
        return playbackEngine;
    }

    public void syncRuntimePrefs() {
        HttpClientRouter.setForceLegacyTls(prefs.isForceLegacyTls());
        repository.setAuthCookie(prefs.getAuthCookie());
        repository.setCustomMirrorUrl(prefs.getCustomMirrorUrl());
    }
}
