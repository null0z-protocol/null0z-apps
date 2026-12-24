// A QR code on the screen (`Code`).
package org.null0z.wallet;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.View;

/** The code, drawn dark on white as wide as it is given room, with the quiet border of four cells a reader needs. */
final class Qr extends View {
    private final Paint paint = new Paint();
    private final Code code;

    Qr(Context context, String text) {
        super(context);
        code = Code.of(text.toUpperCase(java.util.Locale.ROOT));
    }

    /** False when there is no code to show. */
    boolean made() {
        return code != null;
    }

    @Override
    protected void onMeasure(int wide, int high) {
        int side = MeasureSpec.getSize(wide);
        setMeasuredDimension(side, side);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        canvas.drawColor(0xffffffff);
        if (code == null) {
            return;
        }
        // Whole pixels a cell, so no cell is blurred; what is left over goes round the code.
        int cell = Math.max(1, getWidth() / (code.size + 8)), from = (getWidth() - cell * code.size) / 2;
        paint.setColor(0xff000000);
        for (int y = 0; y < code.size; y++) {
            for (int x = 0; x < code.size; x++) {
                if (code.dark[y][x]) {
                    canvas.drawRect(from + x * cell, from + y * cell, from + (x + 1) * cell, from + (y + 1) * cell,
                        paint);
                }
            }
        }
    }
}
