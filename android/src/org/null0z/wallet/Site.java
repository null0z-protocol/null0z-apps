// The wallet's answer on its way to the site that asked (the coin's docs/running.md).
package org.null0z.wallet;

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

    private Site() { }

    /**
     * Posts `answer` to `to` over HTTPS, with the certificate checked as the phone checks every site's: the site's
     * status, or 0 if it did not reply. No redirect is followed, no cookie is sent or kept, and the site learns
     * nothing of the phone. It waits; not for the main thread.
     */
    static int post(String to, String answer) {
        FutureTask<Integer> reply = new FutureTask<>(() -> {
            HttpsURLConnection site = (HttpsURLConnection) new URL(to).openConnection();
            try {
                byte[] body = answer.getBytes(StandardCharsets.UTF_8);
                site.setConnectTimeout(WAIT * 1000);
                site.setReadTimeout(WAIT * 1000);
                site.setInstanceFollowRedirects(false);
                site.setUseCaches(false);
                site.setRequestMethod("POST");
                site.setRequestProperty("User-Agent", "null0z");
                site.setRequestProperty("Content-Type", "text/plain");
                site.setDoOutput(true);
                // Of a length told before, it is never sent again unasked: a site takes one answer to a request, and
                // would call the second another person's.
                site.setFixedLengthStreamingMode(body.length);
                site.getOutputStream().write(body);
                return site.getResponseCode();
            } finally {
                site.disconnect();
            }
        });
        new Thread(reply).start();
        try {
            return reply.get(WAIT, TimeUnit.SECONDS);
        } catch (ExecutionException | TimeoutException silent) {
            return 0;
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
            return 0;
        }
    }
}
