package org.null0z.wallet;

import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.LinearGradient;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.drawable.Drawable;

/** A balance card's face: its colour from top to bottom and, in two of its three styles, the coin's mark. */
final class Face extends Drawable {
    /** The styles: the colour alone, a small mark in the corner, or a large one behind a sweep of light. */
    static final int PLAIN = 0, SMALL = 1, LARGE = 2;
    private final int[] colours;
    private final int style;
    private final float radius;
    private final Drawable mark;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path edge = new Path();
    private final RectF box = new RectF();

    Face(int[] colours, int style, float radius, Drawable mark) {
        this.colours = colours;
        this.style = style;
        this.radius = radius;
        this.mark = mark;
    }

    /** Whether a face of these colours is pale, so what is written on it is dark. */
    static boolean pale(int[] colours) {
        int c = colours[0];
        return (((c >> 16) & 255) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114) / 1000 > 165;
    }

    @Override
    public void draw(Canvas canvas) {
        box.set(getBounds());
        float w = box.width(), h = box.height();
        boolean pale = pale(colours);
        int light = pale ? 0x000000 : 0xffffff;
        paint.setStyle(Paint.Style.FILL);
        // The paint keeps the faint colour of the edge drawn last: the face itself is opaque.
        paint.setColor(0xff000000);
        paint.setShader(new LinearGradient(0, box.top, 0, box.bottom, colours[0], colours[1], Shader.TileMode.CLAMP));
        canvas.drawRoundRect(box, radius, radius, paint);
        paint.setShader(null);
        edge.rewind();
        edge.addRoundRect(box, radius, radius, Path.Direction.CW);
        canvas.save();
        canvas.clipPath(edge);
        if (style == LARGE) {
            paint.setColor(0x14000000 | (pale ? 0xffffff : light));
            canvas.drawOval(box.left - w * 0.35f, box.top + h * 0.46f, box.left + w * 1.6f, box.top + h * 2.4f, paint);
            float x = box.left + w * 0.80f, y = box.top + h * 0.52f, r = h * 0.50f;
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(h * 0.085f);
            paint.setColor(0x2e000000 | 0xffffff);
            canvas.drawCircle(x, y, r, paint);
            mark.setAlpha(0x55);
            mark.setBounds((int) (x - r * 0.6f), (int) (y - r * 0.6f), (int) (x + r * 0.6f), (int) (y + r * 0.6f));
            mark.draw(canvas);
        } else if (style == SMALL) {
            float side = h * 0.16f, in = h * 0.09f;
            mark.setAlpha(0xb0);
            mark.setBounds((int) (box.right - in - side), (int) (box.bottom - in - side), (int) (box.right - in),
                (int) (box.bottom - in));
            mark.draw(canvas);
        }
        canvas.restore();
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(Math.max(1, h / 220));
        paint.setColor(0x30ffffff);
        canvas.drawPath(edge, paint);
    }

    @Override
    public void getOutline(Outline outline) {
        outline.setRoundRect(getBounds(), radius);
    }

    @Override
    public void setAlpha(int alpha) {
    }

    @Override
    public void setColorFilter(ColorFilter filter) {
    }

    @Override
    public int getOpacity() {
        return PixelFormat.TRANSLUCENT;
    }
}
