// The program that opens a stranger's files, `libpicture.so`, run where Android gives it nothing of this app's: an
// isolated process has no file of ours, no network and no permission, whatever a file makes of the program that reads it.
package org.null0z.wallet;

import android.app.Service;
import android.content.Intent;
import android.os.Binder;
import android.os.IBinder;
import android.os.Parcel;
import android.os.ParcelFileDescriptor;
import android.os.RemoteException;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

public final class Apart extends Service {
    @Override
    public IBinder onBind(Intent asked) {
        return new Binder() {
            /** Starts the program: what it hears comes from the first of the two pipes handed over, and what it says goes into the second. */
            @Override
            protected boolean onTransact(int code, Parcel hand, Parcel took, int flags) throws RemoteException {
                if (code != FIRST_CALL_TRANSACTION) {
                    return super.onTransact(code, hand, took, flags);
                }
                InputStream hears = new ParcelFileDescriptor.AutoCloseInputStream(hand.readFileDescriptor());
                OutputStream says = new ParcelFileDescriptor.AutoCloseOutputStream(hand.readFileDescriptor());
                try {
                    Process program = new ProcessBuilder(getApplicationInfo().nativeLibraryDir + "/libpicture.so")
                        .redirectError(new File("/dev/null")).start();
                    passes(hears, program.getOutputStream(), program);
                    passes(program.getInputStream(), says, program);
                    return true;
                } catch (IOException none) {
                    return false;
                }
            }
        };
    }

    /** Passes on what comes `from` one until either end closes, and then ends the program. */
    private static void passes(InputStream from, OutputStream to, Process program) {
        new Thread(() -> {
            byte[] part = new byte[1 << 16];
            try (InputStream in = from; OutputStream out = to) {
                for (int size = in.read(part); size >= 0; size = in.read(part)) {
                    out.write(part, 0, size);
                    out.flush();
                }
            } catch (IOException ended) {
                // Whoever closed it is done.
            }
            program.destroy();
        }).start();
    }
}
