// What the program apart answers of an NFT: a picture as pixels, and the words of its card. The desktop app's folder
// `picture` has that program and says how it is spoken with. What it says is believed no more than the files it is given.
package org.null0z.wallet;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;

final class Drawn {
    /** Most files asked for: a card, 8 tables, 16 pictures, and the image where a drawing cannot be had. */
    private static final int FILES = 26;
    /** Most bytes of a file, and of each of the three things the card says that are shown. */
    private static final int FILE = 1 << 20, WORDS = 4096;

    /** The picture's width and height, 0 for none, and its pixels as Android counts colours. */
    final int width, height;
    final int[] colours;
    /** The card's name, its collection and its description: anyone's to choose. */
    final String[] says;

    private Drawn(int width, int height, int[] colours, String[] says) {
        this.width = width;
        this.height = height;
        this.colours = colours;
        this.says = says;
    }

    /** What gives the file of a name, of at most so many bytes, or null. */
    interface Files {
        byte[] file(String name, int most);
    }

    /**
     * Says the NFT's `data` to the program apart and the most pixels wide or high its picture may be, has `files` fetch
     * what it asks for, and takes its answer; or null if it ends without one.
     */
    static Drawn asked(InputStream from, OutputStream to, byte[] data, int side, Files files) throws IOException {
        DataInputStream said = new DataInputStream(from);
        to.write(number(side));
        say(to, data);
        for (int asked = 0; asked <= FILES; asked++) {
            int what = said.read();
            if (what == '=') {
                return read(said, side);
            }
            if (what != '?' || asked == FILES) {
                return null;
            }
            byte[] name = new byte[64];
            said.readFully(name);
            StringBuilder hex = new StringBuilder();
            for (byte one : name) {
                hex.append(Character.forDigit(one >> 4 & 15, 16)).append(Character.forDigit(one & 15, 16));
            }
            int most = Integer.reverseBytes(said.readInt());
            byte[] file = files.file(hex.toString(), most < 0 ? FILE : Math.min(most, FILE));
            say(to, file == null ? new byte[0] : file);
        }
        return null;
    }

    private static byte[] number(int number) {
        return ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(number).array();
    }

    private static void say(OutputStream to, byte[] what) throws IOException {
        to.write(number(what.length));
        to.write(what);
        to.flush();
    }

    private static Drawn read(DataInputStream from, int side) throws IOException {
        int width = Integer.reverseBytes(from.readInt()), height = Integer.reverseBytes(from.readInt());
        if (width < 0 || height < 0 || width > side || height > side) {
            return null;
        }
        byte[] rgba = part(from, side * side * 4);
        if (rgba == null || rgba.length != width * height * 4) {
            return null;
        }
        int[] colours = new int[width * height];
        for (int n = 0; n < colours.length; n++) {
            colours[n] = (rgba[4 * n + 3] & 255) << 24 | (rgba[4 * n] & 255) << 16 | (rgba[4 * n + 1] & 255) << 8
                | rgba[4 * n + 2] & 255;
        }
        String[] says = new String[3];
        for (int n = 0; n < says.length; n++) {
            byte[] words = part(from, WORDS);
            if (words == null) {
                return null;
            }
            says[n] = new String(words, StandardCharsets.UTF_8);
        }
        return new Drawn(width, height, colours, says);
    }

    /** The bytes that stand after their length, or null for more than `most`. */
    private static byte[] part(DataInputStream from, int most) throws IOException {
        int size = Integer.reverseBytes(from.readInt());
        if (size < 0 || size > most) {
            return null;
        }
        byte[] part = new byte[size];
        from.readFully(part);
        return part;
    }
}
