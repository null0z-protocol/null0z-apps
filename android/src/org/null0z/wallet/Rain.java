package org.null0z.wallet;

import android.animation.ValueAnimator;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.os.SystemClock;
import android.view.View;
import java.util.Random;

/** Columns of hex digits falling, as on the site: the first screen's background. Still where animations are off. */
final class Rain extends View {
    private static final String HEX = "0123456789abcdef";
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Random random = new Random();
    private final int ink;
    private final float high;
    private float wide;
    private float[] head, speed, length;
    private char[][] digits;
    private long before;

    Rain(Context context, int ink, float high) {
        super(context);
        this.ink = ink & 0xffffff;
        this.high = high;
        paint.setTypeface(Typeface.MONOSPACE);
        paint.setTextSize(high * 0.72f);
        wide = paint.measureText("0") * 1.5f;
    }

    @Override
    protected void onSizeChanged(int w, int h, int oldw, int oldh) {
        int columns = (int) (w / wide) + 1, rows = (int) (h / high) + 1;
        head = new float[columns];
        speed = new float[columns];
        length = new float[columns];
        digits = new char[columns][rows];
        for (int c = 0; c < columns; c++) {
            fall(c, random.nextFloat() * rows * 1.6f - rows * 0.3f);
            for (int r = 0; r < rows; r++) {
                digits[c][r] = HEX.charAt(random.nextInt(16));
            }
        }
    }

    private void fall(int column, float from) {
        head[column] = from;
        speed[column] = 3 + random.nextFloat() * 8;
        length[column] = 5 + random.nextFloat() * 14;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        if (digits == null) {
            return;
        }
        long now = SystemClock.uptimeMillis();
        boolean moving = ValueAnimator.areAnimatorsEnabled();
        float passed = before == 0 || !moving ? 0 : Math.min(0.1f, (now - before) / 1000f);
        before = now;
        int rows = digits[0].length;
        for (int c = 0; c < digits.length; c++) {
            head[c] += speed[c] * passed;
            if (head[c] - length[c] > rows) {
                fall(c, -random.nextFloat() * rows * 0.5f);
            }
            int first = Math.max(0, (int) (head[c] - length[c])), end = Math.min(rows - 1, (int) head[c]);
            for (int r = first; r <= end; r++) {
                float back = head[c] - r;
                // The page's own text lies over the lower part: the rain thins out towards the foot.
                float strength = (back < 1 ? 1 : 0.6f * (1 - back / length[c])) * (1 - (float) r / rows);
                if (back < 1 && random.nextInt(4) == 0) {
                    digits[c][r] = HEX.charAt(random.nextInt(16));
                }
                paint.setColor((int) (strength * 0.75f * 255) << 24 | ink);
                canvas.drawText(digits[c], r, 1, c * wide, (r + 1) * high, paint);
            }
        }
        if (moving) {
            postInvalidateDelayed(33);
        }
    }
}
