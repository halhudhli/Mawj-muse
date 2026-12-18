package com.luxo.stream.rust;

import android.content.Context;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.SurfaceView;

import androidx.media3.common.MediaItem;
import androidx.media3.common.PlaybackException;
import androidx.media3.common.Player;
import androidx.media3.exoplayer.ExoPlayer;

import java.io.File;
import java.lang.ref.WeakReference;

/**
 * مشغّل ExoPlayer/Media3 على سطح الفيديو نفسه (SurfaceView).
 * Java رقيقة: تشغيل وإيقاف وتمرير فقط؛ اختيار المحرّك في Rust
 * بقاعدة موج (Auto يبدأ هنا، وفشله يحوّل mpv — انظر
 * feat-player/src/select.rs وبطاقة parity/verify-mawj.md §5).
 */
public final class ExoBridge {
    private static final String TAG = "MawjPlayer";
    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static ExoPlayer player;
    private static WeakReference<SurfaceView> surfaceRef;
    private static Context appContext;

    private ExoBridge() {
    }

    /** ينفّذها Rust: فشل ExoPlayer (تحويل Auto إلى mpv هناك). */
    private static native void nativeOnExoError(String message);

    static void attach(Context context, SurfaceView surface) {
        appContext = context.getApplicationContext();
        surfaceRef = new WeakReference<>(surface);
    }

    private static ExoPlayer ensurePlayer() {
        if (player == null && appContext != null) {
            player = new ExoPlayer.Builder(appContext).build();
            SurfaceView surface = surfaceRef != null ? surfaceRef.get() : null;
            if (surface != null) {
                player.setVideoSurfaceView(surface);
            }
            player.addListener(new Player.Listener() {
                @Override
                public void onPlayerError(PlaybackException error) {
                    Log.e(TAG, "exo error", error);
                    try {
                        nativeOnExoError(String.valueOf(error.getMessage()));
                    } catch (UnsatisfiedLinkError e) {
                        Log.e(TAG, "nativeOnExoError unavailable", e);
                    }
                }
            });
        }
        return player;
    }

    /** يستدعيها Rust: تشغيل ملف/رابط من موضع بالثواني. */
    public static void play(final String urlOrPath, final double startSeconds) {
        MAIN.post(() -> {
            ExoPlayer p = ensurePlayer();
            if (p == null) {
                return;
            }
            Uri uri = urlOrPath.startsWith("http")
                    ? Uri.parse(urlOrPath)
                    : Uri.fromFile(new File(urlOrPath));
            p.setMediaItem(MediaItem.fromUri(uri));
            p.prepare();
            if (startSeconds > 0) {
                p.seekTo((long) (startSeconds * 1000));
            }
            p.setPlayWhenReady(true);
        });
    }

    public static void setPaused(final boolean paused) {
        MAIN.post(() -> {
            if (player != null) {
                player.setPlayWhenReady(!paused);
            }
        });
    }

    public static void seekBy(final double deltaSeconds) {
        MAIN.post(() -> {
            if (player != null) {
                long target = Math.max(0,
                        player.getCurrentPosition() + (long) (deltaSeconds * 1000));
                player.seekTo(target);
            }
        });
    }

    public static void stop() {
        MAIN.post(() -> {
            if (player != null) {
                player.stop();
                player.clearMediaItems();
            }
        });
    }

    public static void release() {
        MAIN.post(() -> {
            if (player != null) {
                player.release();
                player = null;
            }
        });
    }
}
