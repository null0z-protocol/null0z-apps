// An NFT's files, fetched from the address its maker gave (the coin's docs/nfts.md): over HTTPS alone, from one place on
// the internet and none in a home's own network, with no cookie and nothing said of where we come from, and no redirect
// followed. No more is read than a file may have, nor for longer than all of them may take. Whoever has that address
// learns that someone at this phone's looks at the NFT, so nothing is fetched but what the person opens.
package org.null0z.wallet;

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import javax.net.ssl.SSLParameters;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.SSLSocketFactory;

final class Maker implements AutoCloseable {
    /** How long all the files of one NFT may take, and one place to answer at all, in milliseconds. */
    private static final int WAIT = 45_000, CONNECT = 10_000;
    /** The most read of what stands before a file. */
    private static final int HEAD = 1 << 14;

    private final String host;
    /** What a file's name comes after. */
    private final String path;
    /** The one place asked: the name is looked up once. */
    private InetAddress at;
    private final long until = System.nanoTime() + WAIT * 1_000_000L;
    /** The link the last file came over, if it can be asked again. */
    private volatile Socket link;
    private InputStream from;

    /** The maker's address `from`, `https://`, a site and a path that ends with a slash, once it answers. */
    Maker(String from) throws IOException {
        int site = from.indexOf('/', 8);
        if (!from.startsWith("https://") || site < 0) {
            throw new IOException("no address");
        }
        host = from.substring(8, site);
        path = from.substring(site);
        for (InetAddress place : InetAddress.getAllByName(host)) {
            at = place;
            if (outside(place.getAddress()) && linked()) {
                return;
            }
        }
        throw new IOException("no answer");
    }

    private boolean linked() {
        try {
            Socket tcp = new Socket();
            link = tcp;
            // A name can have any number of places that never answer: none is tried once the time is over.
            tcp.connect(new InetSocketAddress(at, 443), Math.min(left(), CONNECT));
            SSLSocket tls = (SSLSocket) ((SSLSocketFactory) SSLSocketFactory.getDefault())
                .createSocket(tcp, host, 443, true);
            link = tls;
            // Without this a certificate of any site's would do.
            SSLParameters sure = tls.getSSLParameters();
            sure.setEndpointIdentificationAlgorithm("HTTPS");
            tls.setSSLParameters(sure);
            from = new BufferedInputStream(timed(tls));
            tls.setSoTimeout(left());
            tls.startHandshake();
            return true;
        } catch (IOException silent) {
            close();
            return false;
        }
    }

    /** What comes over `tls`, until the time for all the files is over, however slowly something still comes. */
    private InputStream timed(Socket tls) throws IOException {
        InputStream in = tls.getInputStream();
        return new InputStream() {
            @Override
            public int read() throws IOException {
                byte[] one = new byte[1];
                return read(one, 0, 1) < 0 ? -1 : one[0] & 255;
            }

            @Override
            public int read(byte[] into, int start, int most) throws IOException {
                tls.setSoTimeout(left());
                return in.read(into, start, most);
            }
        };
    }

    private int left() throws IOException {
        long left = (until - System.nanoTime()) / 1_000_000;
        if (left <= 0) {
            throw new SocketTimeoutException();
        }
        return (int) left;
    }

    /**
     * The file of this name, or null if there is none of at most `most` bytes. Whether it is the right one its name
     * says, to the program that takes it.
     */
    byte[] file(String name, int most) {
        // A link that was asked before may have ended since: then once more, over a new one.
        for (int tries = link == null ? 1 : 2; tries > 0; tries--) {
            if (link == null && !linked()) {
                return null;
            }
            try {
                Answer answer = asked(from, link.getOutputStream(), host, path + name, most);
                if (!answer.stays) {
                    close();
                }
                return answer.file;
            } catch (IOException ended) {
                close();
            }
        }
        return null;
    }

    /** Ends the link, also under a thread that reads from it. */
    @Override
    public void close() {
        Socket ends = link;
        link = null;
        try {
            if (ends != null) {
                ends.close();
            }
        } catch (IOException gone) {
            // It is what was asked.
        }
    }

    /**
     * Whether `at` is on the internet. A name anyone may have chosen can also lead to this phone, to the router of its
     * home or to a machine beside it, which take a request from inside for one of the person's own.
     */
    static boolean outside(byte[] at) {
        int a = at[0] & 255, b = at[1] & 255, c = at[2] & 255, d = at[3] & 255;
        if (at.length == 4) {
            boolean kept = a == 0 || a == 10 || a == 127 || a >= 224 || a == 100 && b >= 64 && b < 128
                || a == 169 && b == 254 || a == 172 && b >= 16 && b < 32
                || a == 192 && (b == 168 || b == 0 && (c == 0 || c == 2) || b == 88 && c == 99)
                || a == 198 && (b == 18 || b == 19 || b == 51 && c == 100) || a == 203 && b == 0 && c == 113;
            return !kept;
        }
        // Where a network has no IPv4 of its own, the IPv4 address stands in the last four bytes.
        byte[] through = {0, 0x64, (byte) 0xff, (byte) 0x9b, 0, 0, 0, 0, 0, 0, 0, 0};
        if (Arrays.equals(Arrays.copyOf(at, 12), through)) {
            return outside(Arrays.copyOfRange(at, 12, 16));
        }
        // Those that carry an IPv4 address in the middle, and those of examples.
        boolean kept = a == 0x20 && (b == 2 || b == 1 && (c == 0 && d == 0 || c == 0x0d && d == 0xb8));
        return (a & 0xe0) == 0x20 && !kept;
    }

    /** What came of asking for a file: the file or null, and whether the link can be asked again. */
    static final class Answer {
        final byte[] file;
        final boolean stays;

        Answer(byte[] file, boolean stays) {
            this.file = file;
            this.stays = stays;
        }
    }

    /** Asks for `path`: the file, if that is what the answer is and it has at most `most` bytes. Throws if the link ended. */
    static Answer asked(InputStream from, OutputStream to, String host, String path, int most) throws IOException {
        to.write(("GET " + path + " HTTP/1.1\r\nHost: " + host + "\r\nUser-Agent: null0z\r\n\r\n")
            .getBytes(StandardCharsets.US_ASCII));
        to.flush();
        int[] left = {HEAD};
        String first = line(from, left);
        String pieces = "", size = null, link = "";
        for (String field = line(from, left); !field.isEmpty(); field = line(from, left)) {
            int colon = Math.max(field.indexOf(':'), 0);
            String value = field.substring(Math.min(colon + 1, field.length())).trim();
            switch (field.substring(0, colon).toLowerCase(java.util.Locale.ROOT)) {
                case "transfer-encoding": pieces = value; break;
                case "content-length": size = value; break;
                case "connection": link = value; break;
                default:
            }
        }
        // Any other answer is no file, and one that names another address above all.
        if (!first.startsWith("HTTP/1.") || !first.startsWith(" 200", 8)) {
            return new Answer(null, false);
        }
        boolean stays = first.startsWith("HTTP/1.1") && !link.equalsIgnoreCase("close");
        if (pieces.equalsIgnoreCase("chunked")) {
            byte[] file = pieces(from, most);
            return new Answer(file, stays && file != null);
        }
        if (size == null) {
            byte[] file = read(from, most + 1, false);
            return new Answer(file.length > most ? null : file, false);
        }
        long said = number(size, 10);
        return said > most ? new Answer(null, false) : new Answer(read(from, (int) said, true), stays);
    }

    /** A file that comes in pieces, each after its size in hex and the last of none; null if it is longer than `most`. */
    private static byte[] pieces(InputStream from, int most) throws IOException {
        ByteArrayOutputStream file = new ByteArrayOutputStream();
        while (true) {
            long size = number(line(from, new int[] {HEAD}).split(";", 2)[0].trim(), 16);
            if (size > most - file.size()) {
                return null;
            }
            file.write(read(from, (int) size, true));
            // After a piece its line ends; after the last, more fields may stand before the empty line, a few and no more.
            for (int more = size > 0 ? 1 : 16; !line(from, new int[] {HEAD}).isEmpty(); more--) {
                if (more == 1) {
                    throw new IOException("no end");
                }
            }
            if (size == 0) {
                return file.toByteArray();
            }
        }
    }

    /** A number of digits alone, or more than any file has for one too long. */
    private static long number(String said, int base) throws IOException {
        if (!said.matches(base == 16 ? "[0-9a-fA-F]+" : "[0-9]+")) {
            throw new IOException("no number");
        }
        return said.length() > 15 ? Long.MAX_VALUE : Long.parseLong(said, base);
    }

    /** The next `size` bytes, or those there are if it need not be `whole`. */
    private static byte[] read(InputStream from, int size, boolean whole) throws IOException {
        byte[] all = new byte[size];
        int at = 0;
        for (int read = 0; at < size && read >= 0; at += Math.max(read, 0)) {
            read = from.read(all, at, size - at);
        }
        if (whole && at < size) {
            throw new EOFException();
        }
        return at == size ? all : Arrays.copyOf(all, at);
    }

    /** The next line without its end, out of the bytes that are `left` for it. */
    private static String line(InputStream from, int[] left) throws IOException {
        StringBuilder line = new StringBuilder();
        for (int next = from.read(); next != '\n'; next = from.read()) {
            if (next < 0 || --left[0] <= 0) {
                throw new EOFException();
            }
            line.append((char) next);
        }
        int end = line.length() - 1;
        if (end < 0 || line.charAt(end) != '\r') {
            throw new IOException("no line");
        }
        return line.substring(0, end);
    }
}
