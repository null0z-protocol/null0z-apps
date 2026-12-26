// The wallet's answer on its way to the site that asked, and the transaction an action goes with on its way back (the
// coin's docs/running.md).
package org.null0z.wallet;

import android.os.SystemClock;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import javax.net.ssl.HttpsURLConnection;

final class Site {
    /** How long the site has to take the answer, in seconds, looking its name up included. */
    private static final int WAIT = 30;

    /** The most read of a reply: 128 kB of transactions as text, and a little more. */
    private static final int MOST = (1 << 17) + (1 << 10);

    /** The status of a site with no room for an answer just now: it took nothing, and the same answer is still good. */
    static final int LATER = 429;
    /** How many times it is then sent again, and how long apart in milliseconds: sites count by the minute. */
    private static final int TIMES = 5, APART = 15_000;

    /** The site's status, or 0 if it did not reply. */
    final int status;
    /** What it replied, if that was to be read whole. */
    final String text;

    private Site(int status, String text) {
        this.status = status;
        this.text = text;
    }

    /**
     * Posts `answer` to `to` over HTTPS, or with none asks for what is there, with the certificate checked as the
     * phone checks every site's. The text of the reply is read only if `whole`, and cut at `MOST`: the wallet refuses
     * a transaction that is not whole. No redirect is followed, no cookie is sent or kept, and the site learns
     * nothing of the phone. It waits; not for the main thread.
     */
    static Site ask(String to, String answer, boolean whole) {
        FutureTask<Site> reply = new FutureTask<>(() -> {
            HttpsURLConnection site = (HttpsURLConnection) new URL(to).openConnection();
            try {
                site.setConnectTimeout(WAIT * 1000);
                site.setReadTimeout(WAIT * 1000);
                site.setInstanceFollowRedirects(false);
                site.setUseCaches(false);
                site.setRequestProperty("User-Agent", "null0z");
                if (answer != null) {
                    byte[] body = answer.getBytes(StandardCharsets.UTF_8);
                    site.setRequestMethod("POST");
                    site.setRequestProperty("Content-Type", "text/plain");
                    site.setDoOutput(true);
                    // Of a length told before, it is never sent again unasked: a site takes one answer to a request,
                    // and would call the second another person's.
                    site.setFixedLengthStreamingMode(body.length);
                    site.getOutputStream().write(body);
                }
                int status = site.getResponseCode();
                return new Site(status, whole && status == 200 ? read(site.getInputStream()) : "");
            } finally {
                site.disconnect();
            }
        });
        new Thread(reply).start();
        try {
            return reply.get(WAIT, TimeUnit.SECONDS);
        } catch (ExecutionException | TimeoutException silent) {
            return new Site(0, "");
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
            return new Site(0, "");
        }
    }

    /** Sends `answer` to `to`, again while the site has no room for it: its last status. It waits, as `ask` does. */
    static int send(String to, String answer) {
        int status = ask(to, answer, false).status;
        for (int again = 0; status == LATER && again < TIMES; again++) {
            SystemClock.sleep(APART);
            status = ask(to, answer, false).status;
        }
        return status;
    }

    private static String read(InputStream from) throws java.io.IOException {
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        byte[] part = new byte[8192];
        for (int size = from.read(part); size >= 0 && all.size() < MOST; size = from.read(part)) {
            all.write(part, 0, size);
        }
        return new String(all.toByteArray(), StandardCharsets.UTF_8);
    }

    /** The transaction in the reply to the answer to an action that goes with one: a line under `taken`; or null. */
    String brought() {
        String under = text.startsWith("taken\n") ? text.substring(6).trim() : "";
        return under.isEmpty() ? null : under;
    }
}
