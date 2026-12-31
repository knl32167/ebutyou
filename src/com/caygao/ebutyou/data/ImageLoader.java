package com.caygao.ebutyou.data;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.Shader;
import android.os.Handler;
import android.os.Looper;
import android.widget.ImageView;

import com.caygao.ebutyou.net.HttpResponseData;
import com.caygao.ebutyou.net.HttpTransport;

import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Memory-safe RGB_565 thumbnail/avatar loader using HttpTransport (works over TLS 1.2 on API 10).
 * Uses a manual LinkedHashMap LRU cache instead of android.util.LruCache (API 12+).
 */
public final class ImageLoader {
    private final HttpTransport http;
    private final ExecutorService executor;
    private final Handler mainHandler;
    private final LinkedHashMap<String, Bitmap> cache;
    private final long maxCacheBytes;
    private long currentCacheBytes = 0L;

    public ImageLoader(HttpTransport http) {
        this.http = http;
        this.executor = Executors.newFixedThreadPool(3);
        this.mainHandler = new Handler(Looper.getMainLooper());
        long heapCap = Runtime.getRuntime().maxMemory() / 10L;
        this.maxCacheBytes = Math.max(1024L * 1024L, Math.min(heapCap, 8L * 1024L * 1024L));
        this.cache = new LinkedHashMap<String, Bitmap>(32, 0.75f, true);
    }

    public void load(final String url, final ImageView target, final int maxWidthPx) {
        if (target == null) return;
        target.setTag(url);
        if (url == null || url.length() == 0) {
            target.setImageBitmap(null);
            return;
        }
        final String key = url + "#" + maxWidthPx;
        Bitmap cached = getFromCache(key);
        if (cached != null && !cached.isRecycled()) {
            target.setImageBitmap(cached);
            return;
        }
        target.setImageBitmap(null);
        executor.execute(new Runnable() {
            @Override
            public void run() {
                final Bitmap bmp = downloadAndDecode(url, maxWidthPx);
                if (bmp == null) return;
                putInCache(key, bmp);
                mainHandler.post(new Runnable() {
                    @Override
                    public void run() {
                        Object tag = target.getTag();
                        if (url.equals(tag) && !bmp.isRecycled()) {
                            target.setImageBitmap(bmp);
                        }
                    }
                });
            }
        });
    }

    public void loadCircle(final String url, final ImageView target, final int maxWidthPx) {
        if (target == null) return;
        target.setTag(url);
        if (url == null || url.length() == 0) {
            target.setImageBitmap(null);
            return;
        }
        final String key = url + "#circle#" + maxWidthPx;
        Bitmap cached = getFromCache(key);
        if (cached != null && !cached.isRecycled()) {
            target.setImageBitmap(cached);
            return;
        }
        target.setImageBitmap(null);
        executor.execute(new Runnable() {
            @Override
            public void run() {
                Bitmap raw = downloadAndDecode(url, maxWidthPx);
                if (raw == null) return;
                final Bitmap circle = toCircleBitmap(raw);
                if (circle != raw && !raw.isRecycled()) {
                    raw.recycle();
                }
                if (circle == null) return;
                putInCache(key, circle);
                mainHandler.post(new Runnable() {
                    @Override
                    public void run() {
                        Object tag = target.getTag();
                        if (url.equals(tag) && !circle.isRecycled()) {
                            target.setImageBitmap(circle);
                        }
                    }
                });
            }
        });
    }

    private static Bitmap toCircleBitmap(Bitmap src) {
        if (src == null || src.isRecycled()) return null;
        int w = src.getWidth();
        int h = src.getHeight();
        int size = Math.min(w, h);
        if (size <= 0) return null;
        try {
            Bitmap out = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
            Canvas canvas = new Canvas(out);
            Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
            BitmapShader shader = new BitmapShader(src, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP);
            Matrix matrix = new Matrix();
            float dx = -((w - size) / 2f);
            float dy = -((h - size) / 2f);
            matrix.setTranslate(dx, dy);
            shader.setLocalMatrix(matrix);
            paint.setShader(shader);
            float r = size / 2f;
            canvas.drawCircle(r, r, r, paint);
            return out;
        } catch (Throwable ignored) {
            return src;
        }
    }

    public void loadDirect(final String url, final int maxWidthPx, final Callback callback) {
        if (url == null || url.length() == 0 || callback == null) return;
        final String key = url + "#" + maxWidthPx;
        final Bitmap cached = getFromCache(key);
        if (cached != null && !cached.isRecycled()) {
            mainHandler.post(new Runnable() {
                @Override public void run() { callback.onLoaded(cached); }
            });
            return;
        }
        executor.execute(new Runnable() {
            @Override
            public void run() {
                final Bitmap bmp = downloadAndDecode(url, maxWidthPx);
                if (bmp == null) return;
                putInCache(key, bmp);
                mainHandler.post(new Runnable() {
                    @Override public void run() { callback.onLoaded(bmp); }
                });
            }
        });
    }

    public synchronized void clear() {
        cache.clear();
        currentCacheBytes = 0L;
    }

    private synchronized Bitmap getFromCache(String key) {
        return cache.get(key);
    }

    private synchronized void putInCache(String key, Bitmap bmp) {
        long bytes = estimateBytes(bmp);
        if (bytes > maxCacheBytes / 2L) return;
        Bitmap prev = cache.put(key, bmp);
        if (prev != null) currentCacheBytes -= estimateBytes(prev);
        currentCacheBytes += bytes;
        Iterator<Map.Entry<String, Bitmap>> it = cache.entrySet().iterator();
        while (currentCacheBytes > maxCacheBytes && it.hasNext()) {
            Map.Entry<String, Bitmap> e = it.next();
            currentCacheBytes -= estimateBytes(e.getValue());
            it.remove();
        }
    }

    private Bitmap downloadAndDecode(String url, int maxWidthPx) {
        HttpResponseData resp = null;
        try {
            resp = http.openStream("GET", url, null, null, 12000);
            if (resp.statusCode != 200) return null;
            byte[] data = resp.readAllBytes(2 * 1024 * 1024);
            if (data.length == 0) return null;

            BitmapFactory.Options bounds = new BitmapFactory.Options();
            bounds.inJustDecodeBounds = true;
            BitmapFactory.decodeByteArray(data, 0, data.length, bounds);

            int sample = 1;
            int targetW = maxWidthPx > 0 ? maxWidthPx : 480;
            while (bounds.outWidth / sample > targetW * 2) {
                sample *= 2;
            }
            BitmapFactory.Options opts = new BitmapFactory.Options();
            opts.inSampleSize = sample;
            opts.inPreferredConfig = Bitmap.Config.RGB_565;
            opts.inPurgeable = true;
            opts.inInputShareable = true;
            return BitmapFactory.decodeByteArray(data, 0, data.length, opts);
        } catch (Throwable ignored) {
            return null;
        } finally {
            HttpResponseData.safeClose(resp);
        }
    }

    private static long estimateBytes(Bitmap b) {
        if (b == null) return 0L;
        return (long) b.getRowBytes() * (long) b.getHeight();
    }

    public interface Callback {
        void onLoaded(Bitmap bitmap);
    }
}
