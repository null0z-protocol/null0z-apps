// The picture of an NFT and what its card says, for one the person opens. The files are a stranger's: `Maker` fetches
// them, and a program apart (`Apart`) checks, opens and draws them. So nothing in this process opens one, and none is ever
// handed to Android's own readers.
package org.null0z.wallet;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.ServiceConnection;
import android.graphics.Bitmap;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.Parcel;
import android.os.ParcelFileDescriptor;
import android.os.RemoteException;
import java.io.IOException;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.Consumer;

final class Picture {
    /** Its files are on their way. */
    static final Picture ASKED = new Picture(null, null);
    /** There is none, or its address did not answer. */
    static final Picture NOTHING = new Picture(null, null);
    /** How many of the NFTs looked at keep their picture until the wallet locks. */
    static final int KEPT = 24;
    /** How long one may take, in seconds, its files fetched. */
    private static final int WAIT = 60;

    /** The picture, or null for a card without one. */
    final Bitmap drawn;
    /** What the card calls it, its collection and more on it, each perhaps empty. */
    final String[] says;

    private Picture(Bitmap drawn, String[] says) {
        this.drawn = drawn;
        this.says = says;
    }

    /**
     * Fetches, opens and draws what the NFT that says `data`, in hex, shows, whose files are at `from`, at most `side`
     * pixels wide and high. `then` gets it, or `NOTHING`, on the main thread, where this is called too.
     */
    static void look(Context context, String data, String from, int side, Consumer<Picture> then) {
        Context app = context.getApplicationContext();
        Handler main = new Handler(Looper.getMainLooper());
        ServiceConnection apart = new ServiceConnection() {
            private boolean asked;

            @Override
            public void onServiceConnected(ComponentName name, IBinder at) {
                if (asked) {
                    return;
                }
                asked = true;
                new Thread(() -> {
                    Picture is = asked(at, data, from, side);
                    main.post(() -> {
                        app.unbindService(this);
                        then.accept(is);
                    });
                }).start();
            }

            @Override
            public void onServiceDisconnected(ComponentName name) {
                // Its pipes closed with it, which is what the thread above waits for.
            }
        };
        if (!app.bindService(new Intent(app, Apart.class), apart, Context.BIND_AUTO_CREATE)) {
            app.unbindService(apart);
            then.accept(NOTHING);
        }
    }

    private static Picture asked(IBinder at, String data, String from, int side) {
        try (Maker maker = new Maker(from)) {
            ParcelFileDescriptor[] hears = ParcelFileDescriptor.createPipe(), says = ParcelFileDescriptor.createPipe();
            try (ParcelFileDescriptor.AutoCloseOutputStream to = new ParcelFileDescriptor.AutoCloseOutputStream(hears[1]);
                 ParcelFileDescriptor.AutoCloseInputStream back = new ParcelFileDescriptor.AutoCloseInputStream(says[0])) {
                // Its ends are its own from here on, so that this one hears when they close.
                boolean started = handed(at, hears[0], says[1]);
                hears[0].close();
                says[1].close();
                if (!started) {
                    return NOTHING;
                }
                FutureTask<Drawn> talk = new FutureTask<>(() -> Drawn.asked(back, to, bytes(data), side, maker::file));
                new Thread(talk).start();
                Drawn is = talk.get(WAIT, TimeUnit.SECONDS);
                return is == null ? NOTHING : new Picture(is.width == 0 || is.height == 0 ? null
                    : Bitmap.createBitmap(is.colours, is.width, is.height, Bitmap.Config.ARGB_8888), is.says);
            }
        } catch (IOException | ExecutionException | TimeoutException | RemoteException none) {
            return NOTHING;
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
            return NOTHING;
        }
    }

    /** Hands the program apart what it hears from and what it says into: whether it started. */
    private static boolean handed(IBinder at, ParcelFileDescriptor hears, ParcelFileDescriptor says)
        throws RemoteException {
        Parcel hand = Parcel.obtain(), took = Parcel.obtain();
        try {
            hand.writeFileDescriptor(hears.getFileDescriptor());
            hand.writeFileDescriptor(says.getFileDescriptor());
            return at.transact(IBinder.FIRST_CALL_TRANSACTION, hand, took, 0);
        } finally {
            hand.recycle();
            took.recycle();
        }
    }

    private static byte[] bytes(String hex) {
        byte[] bytes = new byte[hex.length() / 2];
        for (int at = 0; at < bytes.length; at++) {
            bytes[at] = (byte) Integer.parseInt(hex.substring(2 * at, 2 * at + 2), 16);
        }
        return bytes;
    }
}
