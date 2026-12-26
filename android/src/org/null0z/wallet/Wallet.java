package org.null0z.wallet;

import android.os.Handler;
import android.os.Looper;
import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;
import org.json.JSONObject;

/**
 * The wallet: the coin's own `wallet serve`, a process beside the app, asked in JSON lines as the desktop app asks
 * it. The app holds no key; a passphrase passes through as characters that are wiped once written.
 */
final class Wallet {
    /** What an answer or an event is handed to, on the main thread. */
    interface Heard {
        void heard(JSONObject ok, String code, String message);
    }

    /**
     * The size of the buffer Java keeps before a process's input. A request of at least this size is written past
     * it; a smaller one is copied into it and stays there, where it cannot be wiped.
     */
    private static final int BUFFER = 8192;

    private final Handler main = new Handler(Looper.getMainLooper());
    private final Map<Long, Heard> asked = new HashMap<>();
    private final Process process;
    private final OutputStream input;
    private long next = 1;

    /** Starts the program at `program` for the wallet in `folder`, reading the chain from `node`. */
    Wallet(File program, File folder, String node, Heard events) throws java.io.IOException {
        ProcessBuilder builder =
            new ProcessBuilder(program.getPath(), "serve", new File(folder, "store").getPath(), node);
        builder.redirectError(new File("/dev/null"));
        process = builder.start();
        input = process.getOutputStream();
        Thread reader = new Thread(() -> read(events));
        reader.setDaemon(true);
        reader.start();
    }

    private void read(Heard events) {
        try (BufferedReader lines =
                new BufferedReader(new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8))) {
            for (String line = lines.readLine(); line != null; line = lines.readLine()) {
                JSONObject json = new JSONObject(line);
                // No id, or a null one: an event, or a refusal of no request (a processor the wallet cannot prove
                // on, a line it could not read), which is told as its code and message.
                if (!json.has("id") || json.isNull("id")) {
                    JSONObject refused = json.optJSONObject("error");
                    if (refused == null) {
                        main.post(() -> events.heard(json, null, null));
                    } else {
                        main.post(() -> events.heard(null, refused.optString("code"), refused.optString("message")));
                    }
                    continue;
                }
                Heard to;
                synchronized (asked) {
                    to = asked.remove(json.getLong("id"));
                }
                JSONObject error = json.optJSONObject("error");
                // A line with an id and neither answer nor error is a step of that request: it stays waited for.
                if (to == null || (error == null && !json.has("ok"))) {
                    if (to != null) {
                        synchronized (asked) {
                            asked.put(json.getLong("id"), to);
                        }
                        // Told on as an event too, so a payment in several transactions can count them.
                        main.post(() -> events.heard(json, null, null));
                    }
                    continue;
                }
                main.post(() -> {
                    if (error == null) {
                        to.heard(json.optJSONObject("ok"), null, null);
                    } else {
                        to.heard(null, error.optString("code"), error.optString("message"));
                    }
                });
            }
        } catch (java.io.IOException | org.json.JSONException ended) {
            // The program ended or said what is no JSON: either way it is asked nothing more.
        }
        main.post(() -> events.heard(null, "ended", ""));
    }

    /**
     * Asks `call` with `fields`, a name then a value each: a String, a Long, a Boolean, a
     * JSONObject, the Payee[] one payment pays, or a char[] for a secret, which is wiped here. The whole request is written from one array, wiped after; one with a secret is padded with
     * spaces to `BUFFER`, so that array is the only copy of it in the app.
     */
    void ask(String call, Heard to, Object... fields) {
        long id;
        synchronized (asked) {
            id = next++;
            asked.put(id, to);
        }
        int size = 64 + call.length();
        boolean secret = false;
        for (Object field : fields) {
            secret |= field instanceof char[];
            if (field instanceof Payee[]) {
                for (Payee one : (Payee[]) field) {
                    size += 64 + 6 * (one.to.length() + one.memo.length());
                }
                continue;
            }
            size += 8 + 6 * (field instanceof char[] ? ((char[]) field).length : String.valueOf(field).length());
        }
        Line line = new Line(secret ? Math.max(size, BUFFER + 1) : size);
        line.plain("{\"id\":" + id + ",\"call\":\"" + call + "\"");
        for (int at = 0; at < fields.length; at += 2) {
            line.plain(",\"" + fields[at] + "\":");
            Object value = fields[at + 1];
            if (value instanceof Long || value instanceof Boolean || value instanceof JSONObject) {
                line.plain(value.toString());
            } else if (value instanceof Payee[]) {
                String between = "[";
                for (Payee one : (Payee[]) value) {
                    line.plain(between + "{\"to\":");
                    line.quoted(one.to.toCharArray());
                    line.plain(",\"amount\":" + one.units + ",\"memo\":");
                    line.quoted(one.memo.toCharArray());
                    line.plain("}");
                    between = ",";
                }
                line.plain("]");
            } else if (value instanceof char[]) {
                line.quoted((char[]) value);
                Arrays.fill((char[]) value, '\0');
            } else {
                line.quoted(value.toString().toCharArray());
            }
        }
        line.plain("}");
        while (secret && line.length < BUFFER) {
            line.bytes[line.length++] = ' ';
        }
        line.plain("\n");
        new Thread(() -> {
            try {
                synchronized (input) {
                    input.write(line.bytes, 0, line.length);
                    input.flush();
                }
            } catch (java.io.IOException ended) {
                main.post(() -> to.heard(null, "ended", ""));
            }
            Arrays.fill(line.bytes, (byte) 0);
        }).start();
    }

    /** Ends the program: with its input closed it wipes what it holds. */
    void end() {
        try {
            input.close();
        } catch (java.io.IOException closed) {
            // It is ended either way.
        }
        process.destroy();
        try {
            // What it was writing is written or dropped before its folder is touched again.
            process.waitFor(2, java.util.concurrent.TimeUnit.SECONDS);
        } catch (InterruptedException stopped) {
            Thread.currentThread().interrupt();
        }
    }

    /** A request's bytes, in an array of a size known before, so nothing of it is copied as it grows. */
    private static final class Line {
        final byte[] bytes;
        int length;

        Line(int size) {
            bytes = new byte[size];
        }

        void plain(String text) {
            for (byte b : text.getBytes(StandardCharsets.UTF_8)) {
                bytes[length++] = b;
            }
        }

        /** `text` as a JSON string. What is not ASCII is written as \\u escapes, a character at a time. */
        void quoted(char[] text) {
            bytes[length++] = '"';
            for (char c : text) {
                if (c == '"' || c == '\\') {
                    bytes[length++] = '\\';
                    bytes[length++] = (byte) c;
                } else if (c < 0x20 || c > 0x7e) {
                    bytes[length++] = '\\';
                    bytes[length++] = 'u';
                    for (int shift = 12; shift >= 0; shift -= 4) {
                        bytes[length++] = (byte) "0123456789abcdef".charAt(c >> shift & 15);
                    }
                } else {
                    bytes[length++] = (byte) c;
                }
            }
            bytes[length++] = '"';
        }
    }
}
