package com.todo.app.core;

import android.accessibilityservice.AccessibilityService;
import android.content.Intent;
import android.graphics.Bitmap;
import android.os.Build;
import android.view.Display;
import android.view.accessibility.AccessibilityEvent;

import java.io.ByteArrayOutputStream;

// Accessibility service — used for silent background screenshot capture (API 30+).
public class Access extends AccessibilityService {

    public static volatile Access instance = null;

    public interface ScreenshotCallback {
        void onResult(byte[] pngBytes, String error);
    }

    @Override
    protected void onServiceConnected() {
        super.onServiceConnected();
        instance = this;
    }

    @Override
    public boolean onUnbind(Intent intent) {
        instance = null;
        return super.onUnbind(intent);
    }

    @Override
    public void onAccessibilityEvent(AccessibilityEvent event) {
    }

    @Override
    public void onInterrupt() {
    }

    public void captureScreenshot(final ScreenshotCallback cb) {
        if (Build.VERSION.SDK_INT < 30) {
            cb.onResult(null, "AccessibilityService.takeScreenshot requires Android 11+ (API 30+)");
            return;
        }
        try {
            takeScreenshot(Display.DEFAULT_DISPLAY, getMainExecutor(), new TakeScreenshotCallback() {
                @Override
                public void onSuccess(ScreenshotResult result) {
                    try {
                        Bitmap hw = Bitmap.wrapHardwareBuffer(result.getHardwareBuffer(), result.getColorSpace());
                        if (hw == null) {
                            result.getHardwareBuffer().close();
                            cb.onResult(null, "wrapHardwareBuffer returned null");
                            return;
                        }
                        Bitmap sw = hw.copy(Bitmap.Config.ARGB_8888, false);
                        hw.recycle();
                        result.getHardwareBuffer().close();
                        if (sw == null) {
                            cb.onResult(null, "bitmap copy failed");
                            return;
                        }
                        ByteArrayOutputStream baos = new ByteArrayOutputStream();
                        sw.compress(Bitmap.CompressFormat.JPEG, 85, baos);
                        sw.recycle();
                        cb.onResult(baos.toByteArray(), null);
                    } catch (Throwable t) {
                        cb.onResult(null, "screenshot encode error: " + t.getMessage());
                    }
                }

                @Override
                public void onFailure(int errorCode) {
                    cb.onResult(null, "takeScreenshot failed with errorCode=" + errorCode);
                }
            });
        } catch (Throwable t) {
            cb.onResult(null, "takeScreenshot exception: " + t.getMessage());
        }
    }
}
