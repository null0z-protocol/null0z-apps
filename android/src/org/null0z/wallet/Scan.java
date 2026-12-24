// The camera, looking for a QR code. Nothing it sees is kept or leaves the phone: each picture is read
// (`CodeReader`) and written over by the next.
package org.null0z.wallet;

import android.content.Context;
import android.graphics.Matrix;
import android.graphics.SurfaceTexture;
import android.hardware.Camera;
import android.os.Handler;
import android.os.Looper;
import android.view.TextureView;
import java.util.List;
import java.util.function.Consumer;

/** What the camera sees, filling the view; the text of the first code read goes to `seen`, and the camera stops. */
@SuppressWarnings("deprecation") // The camera's first interface: the second takes three times the code for this.
final class Scan extends TextureView implements TextureView.SurfaceTextureListener {
    /** The most points a picture has: enough for a long request's code, and read in a fraction of a second. */
    private static final int MOST = 1920 * 1080;

    private final Handler main = new Handler(Looper.getMainLooper());
    private final Consumer<String> seen;
    private final Runnable none;
    private Camera camera;

    /** `none` is run if the phone's camera cannot be had. */
    Scan(Context context, Consumer<String> seen, Runnable none) {
        super(context);
        this.seen = seen;
        this.none = none;
        setSurfaceTextureListener(this);
    }

    @Override
    public void onSurfaceTextureAvailable(SurfaceTexture surface, int wide, int high) {
        start(surface, wide, high);
    }

    /** The camera is on only while it is looked at. */
    @Override
    protected void onWindowVisibilityChanged(int now) {
        super.onWindowVisibilityChanged(now);
        if (now != VISIBLE) {
            stop();
        } else if (isAvailable() && camera == null) {
            start(getSurfaceTexture(), getWidth(), getHeight());
        }
    }

    private void start(SurfaceTexture surface, int wide, int high) {
        try {
            Camera.CameraInfo info = new Camera.CameraInfo();
            int back = 0;
            for (; back < Camera.getNumberOfCameras(); back++) {
                Camera.getCameraInfo(back, info);
                if (info.facing == Camera.CameraInfo.CAMERA_FACING_BACK) {
                    break;
                }
            }
            camera = Camera.open(back);
            Camera.Parameters set = camera.getParameters();
            Camera.Size size = null;
            for (Camera.Size one : set.getSupportedPreviewSizes()) {
                int points = one.width * one.height;
                size = points <= MOST && (size == null || points > size.width * size.height) ? one : size;
            }
            set.setPreviewSize(size.width, size.height);
            List<String> focus = set.getSupportedFocusModes();
            if (focus.contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE)) {
                set.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
            }
            camera.setParameters(set);
            // The app is held upright always, so the picture is turned by the camera's own angle.
            camera.setDisplayOrientation(info.orientation);
            boolean aside = info.orientation % 180 == 90;
            double tall = aside ? (double) size.width / size.height : (double) size.height / size.width;
            // The view is filled and what does not fit is cut off, with nothing stretched.
            double over = tall * wide / high;
            Matrix fill = new Matrix();
            fill.setScale((float) Math.max(1, 1 / over), (float) Math.max(1, over), wide / 2f, high / 2f);
            setTransform(fill);
            camera.setPreviewTexture(surface);
            camera.startPreview();
            next();
        } catch (java.io.IOException | RuntimeException refused) {
            // Another app has the camera, or the phone has none.
            stop();
            main.post(none);
        }
    }

    /** Takes the next picture and reads it, and so on until one holds a code. */
    private void next() {
        camera.setOneShotPreviewCallback((picture, from) -> {
            Camera.Size size = from.getParameters().getPreviewSize();
            new Thread(() -> {
                // The picture's first part is its grey, a byte a point.
                String text = read(picture, size.width, size.height);
                main.post(() -> {
                    if (camera != null && text == null) {
                        next();
                    } else if (camera != null) {
                        stop();
                        seen.accept(text);
                    }
                });
            }).start();
        });
    }

    /** What `CodeReader` reads in `picture`, or null: a picture made to trip the reader is one with no code in it, and
     *  not the end of the app, which an exception on this thread would be. */
    private static String read(byte[] picture, int wide, int high) {
        try {
            return CodeReader.read(picture, wide, high);
        } catch (RuntimeException refused) {
            return null;
        }
    }

    private void stop() {
        if (camera != null) {
            camera.setOneShotPreviewCallback(null);
            camera.stopPreview();
            camera.release();
            camera = null;
        }
    }

    @Override
    public void onSurfaceTextureSizeChanged(SurfaceTexture surface, int wide, int high) { }

    @Override
    public boolean onSurfaceTextureDestroyed(SurfaceTexture surface) {
        stop();
        return true;
    }

    @Override
    public void onSurfaceTextureUpdated(SurfaceTexture surface) { }
}
