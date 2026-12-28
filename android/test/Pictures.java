package org.null0z.wallet;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.security.KeyStore;
import java.security.cert.CertificateFactory;
import java.util.Arrays;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocketFactory;
import javax.net.ssl.TrustManagerFactory;

/**
 * Checks how an NFT's files are fetched and what is made of the answer of the program apart:
 * `java -ea org.null0z.wallet.Pictures`, or with a maker's server too, `Pictures <program> <authority.der> <nfts> <port>`:
 * the program built for this computer, and a line for each NFT, what it is, its data in hex and what shows.
 */
final class Pictures {
    private static final String HOST = "files.example", FROM = "/boats/";

    private static void same(Object is, Object should, String of) {
        if (!String.valueOf(is).equals(String.valueOf(should))) {
            throw new AssertionError(of + ": " + is + " in place of " + should);
        }
    }

    public static void main(String[] given) throws Exception {
        places();
        answers();
        pictures();
        if (given.length == 4) {
            made(given[0], given[1], given[2], Integer.parseInt(given[3]));
        }
        System.out.println("pictures: ok");
    }

    private static void places() throws IOException {
        for (String at : ("8.8.8.8 1.1.1.1 100.63.0.1 100.128.0.1 172.15.0.1 172.32.0.1 192.0.1.1 198.17.0.1 223.255.255.1 "
            + "2606:4700::1 2a00:1450::1 64:ff9b::808:808").split(" ")) {
            same(Maker.outside(InetAddress.getByName(at).getAddress()), true, at);
        }
        for (String at : ("0.0.0.0 10.0.0.1 100.64.0.1 100.127.255.1 127.0.0.1 169.254.169.254 172.16.0.1 172.31.0.1 "
            + "192.168.0.1 192.0.0.1 192.0.2.1 192.88.99.1 198.18.0.1 198.19.0.1 198.51.100.1 203.0.113.1 224.0.0.1 "
            + "255.255.255.255 ::1 :: fe80::1 fc00::1 fd12::1 ff02::1 ::7f00:1 64:ff9b::a00:1 64:ff9b::7f00:1 "
            + "2002:a00:1:: 2001::1 2001:db8::1").split(" ")) {
            same(Maker.outside(InetAddress.getByName(at).getAddress()), false, at);
        }
        // An IPv4 address written as an IPv6 one is one to Java already, and is refused in the bytes too.
        byte[] inside = new byte[16];
        inside[10] = inside[11] = (byte) 0xff;
        inside[12] = 127;
        inside[15] = 1;
        same(Maker.outside(inside), false, "::ffff:127.0.0.1");
    }

    /** What is made of an answer: the file, `none` for one that is no file or too long, `ended` for one cut short. */
    private static String answer(String said, int most) {
        ByteArrayOutputStream asked = new ByteArrayOutputStream();
        try {
            Maker.Answer is = Maker.asked(new ByteArrayInputStream(said.getBytes(StandardCharsets.ISO_8859_1)), asked,
                HOST, FROM + "ab", most);
            same(asked, "GET /boats/ab HTTP/1.1\r\nHost: files.example\r\nUser-Agent: null0z\r\n\r\n", "the request");
            return (is.file == null ? "none" : new String(is.file, StandardCharsets.ISO_8859_1))
                + (is.stays ? "" : ", and no more");
        } catch (IOException ended) {
            return "ended";
        }
    }

    private static void answers() {
        String ok = "HTTP/1.1 200 OK\r\n", long20 = "x".repeat(1 << 14);
        String[][] table = {
            {ok + "Content-Length: 5\r\n\r\nboats", "boats"},
            {ok + "content-length:5\r\nSet-Cookie: who=you\r\n\r\nboats", "boats"},
            {ok + "Content-Length: 5\r\nConnection: close\r\n\r\nboats", "boats, and no more"},
            {ok + "Content-Length: 6\r\n\r\nboats!", "boats!"},
            {ok + "Content-Length: 7\r\n\r\nboats!!", "none, and no more"},
            {ok + "Content-Length: 99999999999999999999\r\n\r\n", "none, and no more"},
            {ok + "Content-Length: -5\r\n\r\nboats", "ended"},
            {ok + "Content-Length: 6\r\n\r\nboats", "ended"},
            {ok + "\r\nboats", "boats, and no more"},
            {ok + "\r\nboats and more", "none, and no more"},
            {ok + "Transfer-Encoding: chunked\r\n\r\n3\r\nboa\r\n2;x=y\r\nts\r\n0\r\n\r\n", "boats"},
            {ok + "Transfer-Encoding: chunked\r\n\r\n3\r\nboa\r\n2\r\nts\r\n0\r\nMore: 1\r\n\r\n", "boats"},
            {ok + "Transfer-Encoding: chunked\r\n\r\n3\r\nboa\r\n4\r\nts!!\r\n0\r\n\r\n", "none, and no more"},
            {ok + "Transfer-Encoding: chunked\r\n\r\nffffffff\r\nboats", "none, and no more"},
            {ok + "Transfer-Encoding: chunked\r\n\r\n-1\r\nboats", "ended"},
            {ok + "Transfer-Encoding: chunked\r\n\r\n3\r\nboats", "ended"},
            {ok + "Transfer-Encoding: chunked\r\n\r\n0\r\n" + "a: b\r\n".repeat(20) + "\r\n", "ended"},
            {"HTTP/1.0 200 OK\r\nContent-Length: 5\r\n\r\nboats", "boats, and no more"},
            {"HTTP/1.1 302 Found\r\nLocation: https://192.168.0.1/\r\nContent-Length: 5\r\n\r\nboats", "none, and no more"},
            {"HTTP/1.1 404 Not Found\r\nContent-Length: 5\r\n\r\nboats", "none, and no more"},
            {"HTTP/1.1 206 Partial\r\nContent-Length: 5\r\n\r\nboats", "none, and no more"},
            {"boats\r\n\r\n", "none, and no more"},
            {"boats", "ended"},
            {ok + "More: " + long20 + "\r\n\r\n", "ended"},
            {ok + "More: 1\r\n".repeat(1 << 11) + "\r\n", "ended"},
            {long20 + long20, "ended"},
        };
        for (String[] one : table) {
            same(answer(one[0], 6), one[1], one[0].substring(0, Math.min(90, one[0].length())));
        }
    }

    private static byte[] number(int number) {
        return ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(number).array();
    }

    private static byte[] all(byte[]... parts) {
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        for (byte[] part : parts) {
            all.write(part, 0, part.length);
        }
        return all.toByteArray();
    }

    /** What is made of what the program apart said: the size and the words, `none`, or `ended`. */
    private static String said(byte[]... parts) {
        int[] fetched = {0};
        try {
            Drawn is = Drawn.asked(new ByteArrayInputStream(all(parts)), new ByteArrayOutputStream(), new byte[] {1}, 8,
                (name, most) -> {
                    fetched[0]++;
                    same(name.length(), 128, "a name");
                    same(most <= 1 << 20 && most >= 0, true, "a limit");
                    return null;
                });
            return is == null ? "none after " + fetched[0]
                : is.width + "x" + is.height + " " + String.join("/", is.says) + " after " + fetched[0];
        } catch (IOException ended) {
            return "ended";
        }
    }

    private static void pictures() {
        byte[] asks = all(new byte[] {'?'}, new byte[64], number(-1)), says = {'='};
        byte[] words = all(number(4), "Boat".getBytes(StandardCharsets.UTF_8), number(0), number(0));
        same(said(asks, says, number(1), number(1), number(4), new byte[4], words), "1x1 Boat// after 1", "a picture");
        same(said(says, number(0), number(0), number(0), words), "0x0 Boat// after 0", "words alone");
        same(said(says, number(9), number(1), number(36), new byte[36], words), "none after 0", "too wide");
        same(said(says, number(-1), number(1), number(4), new byte[4], words), "none after 0", "less than none");
        same(said(says, number(1), number(1), number(8), new byte[8], words), "none after 0", "more than its size");
        same(said(says, number(1), number(1), number(-8)), "none after 0", "a length below none");
        same(said(says, number(0), number(0), number(0), number(4097)), "none after 0", "too many words");
        same(said(says, number(1), number(1), number(4), new byte[2]), "ended", "cut short");
        same(said(new byte[] {'!'}), "none after 0", "no word of ours");
        same(said(), "none after 0", "nothing");
        byte[][] endless = new byte[40][];
        Arrays.fill(endless, asks);
        same(said(endless), "none after 26", "asking without end");
    }

    // The whole way, but for the address looked up: a server on this computer is no place on the internet.
    private static void made(String program, String authority, String nfts, int port) throws Exception {
        KeyStore known = KeyStore.getInstance(KeyStore.getDefaultType());
        known.load(null, null);
        known.setCertificateEntry("test", CertificateFactory.getInstance("X.509")
            .generateCertificate(new ByteArrayInputStream(Files.readAllBytes(Paths.get(authority)))));
        TrustManagerFactory trust = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
        trust.init(known);
        SSLContext tls = SSLContext.getInstance("TLS");
        tls.init(null, trust.getTrustManagers(), null);
        SSLSocketFactory links = tls.getSocketFactory();
        for (String line : Files.readAllLines(Paths.get(nfts))) {
            String[] nft = line.split("\t");
            byte[] data = new byte[nft[1].length() / 2];
            for (int at = 0; at < data.length; at++) {
                data[at] = (byte) Integer.parseInt(nft[1].substring(2 * at, 2 * at + 2), 16);
            }
            Process apart = new ProcessBuilder(program).redirectError(ProcessBuilder.Redirect.DISCARD).start();
            String is;
            try {
                Drawn drawn = Drawn.asked(apart.getInputStream(), apart.getOutputStream(), data, 640, (name, most) -> {
                    try (Socket tcp = new Socket("127.0.0.1", port); Socket link = links.createSocket(tcp, HOST, port, true)) {
                        link.setSoTimeout(3_000);
                        long until = System.nanoTime() + 3_000_000_000L;
                        return Maker.asked(new java.io.FilterInputStream(link.getInputStream()) {
                            @Override
                            public int read(byte[] into, int start, int size) throws IOException {
                                if (System.nanoTime() > until) {
                                    throw new IOException("late");
                                }
                                return super.read(into, start, size);
                            }
                        }, link.getOutputStream(), HOST, FROM + name, most).file;
                    } catch (IOException none) {
                        return null;
                    }
                });
                is = drawn == null ? "nothing" : drawn.width == 0 ? "words" : "picture " + drawn.width;
            } catch (IOException ended) {
                is = "nothing";
            } finally {
                apart.destroy();
            }
            same(is, nft[2], nft[0]);
            System.out.println(nft[0] + ": " + is);
        }
    }
}
