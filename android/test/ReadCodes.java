package org.null0z.wallet;

import java.io.DataInputStream;
import java.io.EOFException;

/** Reads grey pictures (width, height, then their bytes) from the input, and says each one's text and its time. */
final class ReadCodes {
    public static void main(String[] none) throws java.io.IOException {
        DataInputStream in = new DataInputStream(new java.io.BufferedInputStream(System.in, 1 << 20));
        java.io.PrintStream out = new java.io.PrintStream(System.out, true, "UTF-8");
        while (true) {
            int wide;
            try {
                wide = in.readInt();
            } catch (EOFException ended) {
                return;
            }
            byte[] grey = new byte[wide * in.readInt()];
            in.readFully(grey);
            long from = System.nanoTime();
            String text = CodeReader.read(grey, wide, grey.length / wide);
            out.println((System.nanoTime() - from) / 1_000_000 + " " + (text == null ? "-" : text.replace("\n", "\\n")));
        }
    }
}
