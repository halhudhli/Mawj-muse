package com.luxo.stream.rust;

import android.content.Context;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.widget.FrameLayout;

/**
 * سطح الفيديو المستقل لمسار mediacodec_embed: SurfaceView عادي
 * خلف سطح Slint الشفاف. يمدّ mpv الإطارات على كامل هذا السطح،
 * فنسبة العرض مسؤوليتنا: Rust يبلّغ أبعاد الفيديو ونضبط هنا
 * مستطيلاً مصحّح النسبة في المنتصف (letterbox حوله من Slint).
 *
 * لا يستهلك اللمس أبداً؛ اللمسات لواجهة Slint فوقه.
 */
public final class VideoSurface extends SurfaceView implements SurfaceHolder.Callback {
    private int videoWidth;
    private int videoHeight;

    public VideoSurface(Context context) {
        super(context);
        getHolder().addCallback(this);
        setClickable(false);
        setFocusable(false);
        setVisibility(GONE);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        return false;
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        PlayerBridge.onSurfaceCreated(holder.getSurface());
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        PlayerBridge.onSurfaceSize(width, height);
        applyVideoRect();
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        // Rust يفصل wid متزامناً داخل هذا الاستدعاء قبل موت السطح.
        PlayerBridge.onSurfaceDestroyed();
    }

    /** من Rust عبر PlayerBridge.onVideoSize، على الخيط الرئيسي. */
    void setVideoSize(int width, int height, int rotate) {
        if (rotate == 90 || rotate == 270) {
            int tmp = width;
            width = height;
            height = tmp;
        }
        videoWidth = width;
        videoHeight = height;
        applyVideoRect();
    }

    private void applyVideoRect() {
        if (videoWidth <= 0 || videoHeight <= 0 || !(getParent() instanceof FrameLayout)) {
            return;
        }
        FrameLayout parent = (FrameLayout) getParent();
        int parentW = parent.getWidth();
        int parentH = parent.getHeight();
        if (parentW <= 0 || parentH <= 0) {
            return;
        }
        float scale = Math.min((float) parentW / videoWidth, (float) parentH / videoHeight);
        int rectW = Math.round(videoWidth * scale);
        int rectH = Math.round(videoHeight * scale);
        FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(rectW, rectH, Gravity.CENTER);
        setLayoutParams(lp);
    }
}
