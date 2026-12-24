// A QR code's cells: ISO/IEC 18004. Made from a text in alphanumeric mode, error correction level L, the smallest
// version that holds it: addresses read the same in capitals, and capitals are what this mode carries, at 5.5 bits a
// letter. `CodeReader` reads codes of every level by the same patterns and masks.
package org.null0z.wallet;

/** The cells of one code. */
final class Code {
    static final String LETTERS = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
    /** Check bytes a block and blocks a code, by level (L, M, Q, H) and version. */
    static final int[][] CHECKS = {
        {7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28,
            30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30},
        {10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28,
            28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28},
        {13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30,
            30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30},
        {17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24,
            30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30}};
    static final int[][] BLOCKS = {
        {1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9,
            9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25},
        {1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17,
            18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49},
        {1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23,
            25, 27, 29, 34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68},
        {1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34,
            30, 32, 35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81}};
    /** The levels as a code names them, in the order above. */
    private static final int[] LEVELS = {1, 0, 3, 2};

    final int size;
    final boolean[][] dark, fixed;

    /** The cells every code of `version` has, the rest light. */
    Code(int version) {
        size = version * 4 + 17;
        dark = new boolean[size][size];
        fixed = new boolean[size][size];
        patterns(version);
    }

    /** The code that says `text`, or null when it does not fit one or has a letter the mode cannot carry. */
    static Code of(String text) {
        for (int at = 0; at < text.length(); at++) {
            if (LETTERS.indexOf(text.charAt(at)) < 0) {
                return null;
            }
        }
        int version = 1, room = 0;
        for (; version <= 40; version++) {
            room = raw(version) / 8 - CHECKS[0][version - 1] * BLOCKS[0][version - 1];
            if (4 + count(version) + 11 * (text.length() / 2) + 6 * (text.length() % 2) <= room * 8) {
                break;
            }
        }
        if (version > 40) {
            return null;
        }
        // The data: the mode, the count, the letters two by two, the end, then the two filling bytes in turn.
        byte[] data = new byte[room];
        int[] bit = {0};
        put(data, bit, 2, 4);
        put(data, bit, text.length(), count(version));
        for (int at = 0; at + 1 < text.length(); at += 2) {
            put(data, bit, LETTERS.indexOf(text.charAt(at)) * 45 + LETTERS.indexOf(text.charAt(at + 1)), 11);
        }
        if (text.length() % 2 == 1) {
            put(data, bit, LETTERS.indexOf(text.charAt(text.length() - 1)), 6);
        }
        put(data, bit, 0, Math.min(4, room * 8 - bit[0]));
        bit[0] = (bit[0] + 7) / 8 * 8;
        for (int fill = 0xec; bit[0] < room * 8; fill ^= 0xec ^ 0x11) {
            put(data, bit, fill, 8);
        }
        Code code = new Code(version);
        code.place(checked(data, version));
        int best = 0, least = Integer.MAX_VALUE;
        for (int mask = 0; mask < 8; mask++) {
            code.mask(mask);
            code.format(mask);
            int penalty = code.penalty();
            if (penalty < least) {
                least = penalty;
                best = mask;
            }
            code.mask(mask);
        }
        code.mask(best);
        code.format(best);
        return code;
    }

    /** Bits of the letter count at a version. */
    static int count(int version) {
        return version < 10 ? 9 : version < 27 ? 11 : 13;
    }

    /** Cells of a version that carry data or checks. */
    static int raw(int version) {
        int cells = (16 * version + 128) * version + 64;
        if (version >= 2) {
            int marks = version / 7 + 2;
            cells -= (25 * marks - 10) * marks - 55;
            if (version >= 7) {
                cells -= 36;
            }
        }
        return cells;
    }

    private static void put(byte[] into, int[] bit, int value, int bits) {
        for (int at = bits - 1; at >= 0; at--, bit[0]++) {
            into[bit[0] >>> 3] |= ((value >>> at) & 1) << (7 - (bit[0] & 7));
        }
    }

    /** The data cut into blocks, each with its Reed-Solomon checks, and the blocks woven byte by byte. */
    private static byte[] checked(byte[] data, int version) {
        int blocks = BLOCKS[0][version - 1], checks = CHECKS[0][version - 1], all = raw(version) / 8;
        int small = blocks - all % blocks, length = all / blocks;
        byte[] divisor = new byte[checks];
        divisor[checks - 1] = 1;
        for (int at = 0, root = 1; at < checks; at++, root = times(root, 2)) {
            for (int j = 0; j < checks; j++) {
                divisor[j] = (byte) times(divisor[j] & 0xff, root);
                if (j + 1 < checks) {
                    divisor[j] ^= divisor[j + 1];
                }
            }
        }
        byte[][] made = new byte[blocks][length + 1];
        for (int block = 0, from = 0; block < blocks; block++) {
            int held = length - checks + (block < small ? 0 : 1);
            System.arraycopy(data, from, made[block], 0, held);
            byte[] rest = new byte[checks];
            for (int at = 0; at < held; at++) {
                int factor = (data[from + at] ^ rest[0]) & 0xff;
                System.arraycopy(rest, 1, rest, 0, checks - 1);
                rest[checks - 1] = 0;
                for (int j = 0; j < checks; j++) {
                    rest[j] ^= times(divisor[j] & 0xff, factor);
                }
            }
            System.arraycopy(rest, 0, made[block], length + 1 - checks, checks);
            from += held;
        }
        byte[] woven = new byte[all];
        for (int at = 0, to = 0; at <= length; at++) {
            for (int block = 0; block < blocks; block++) {
                // A small block has no byte where a large one has its last data byte.
                if (at != length - checks || block >= small) {
                    woven[to++] = made[block][at];
                }
            }
        }
        return woven;
    }

    /** A product in the code's field of 256. */
    static int times(int x, int y) {
        int z = 0;
        for (int at = 7; at >= 0; at--) {
            z = (z << 1) ^ ((z >>> 7) * 0x11d);
            z ^= ((y >>> at) & 1) * x;
        }
        return z & 0xff;
    }

    /** The cells every code of a version has: the timing lines, the three corners, the small marks, the version. */
    private void patterns(int version) {
        for (int at = 0; at < size; at++) {
            fix(6, at, at % 2 == 0);
            fix(at, 6, at % 2 == 0);
        }
        int[][] corners = {{3, 3}, {size - 4, 3}, {3, size - 4}};
        for (int[] corner : corners) {
            for (int dy = -4; dy <= 4; dy++) {
                for (int dx = -4; dx <= 4; dx++) {
                    int far = Math.max(Math.abs(dx), Math.abs(dy)), x = corner[0] + dx, y = corner[1] + dy;
                    if (x >= 0 && x < size && y >= 0 && y < size) {
                        fix(x, y, far != 2 && far != 4);
                    }
                }
            }
        }
        int marks = version == 1 ? 0 : version / 7 + 2;
        int step = version == 32 ? 26 : marks < 2 ? 0 : (version * 4 + marks * 2 + 1) / (marks * 2 - 2) * 2;
        int[] where = new int[marks];
        for (int at = marks - 1, place = size - 7; at >= 1; at--, place -= step) {
            where[at] = place;
        }
        if (marks > 0) {
            where[0] = 6;
        }
        for (int i = 0; i < marks; i++) {
            for (int j = 0; j < marks; j++) {
                if (i == 0 && j == 0 || i == 0 && j == marks - 1 || i == marks - 1 && j == 0) {
                    continue;
                }
                for (int dy = -2; dy <= 2; dy++) {
                    for (int dx = -2; dx <= 2; dx++) {
                        fix(where[i] + dx, where[j] + dy, Math.max(Math.abs(dx), Math.abs(dy)) != 1);
                    }
                }
            }
        }
        format(0);
        if (version >= 7) {
            int rest = version;
            for (int at = 0; at < 12; at++) {
                rest = (rest << 1) ^ ((rest >>> 11) * 0x1f25);
            }
            int bits = version << 12 | rest;
            for (int at = 0; at < 18; at++) {
                boolean on = ((bits >>> at) & 1) != 0;
                fix(size - 11 + at % 3, at / 3, on);
                fix(at / 3, size - 11 + at % 3, on);
            }
        }
    }

    /** The 15 bits that name a level and a mask. */
    static int named(int level, int mask) {
        int data = LEVELS[level] << 3 | mask, rest = data;
        for (int at = 0; at < 10; at++) {
            rest = (rest << 1) ^ ((rest >>> 9) * 0x537);
        }
        return (data << 10 | rest) ^ 0x5412;
    }

    /** Level L and the mask, written twice beside the corners. */
    private void format(int mask) {
        int bits = named(0, mask);
        for (int at = 0; at <= 5; at++) {
            fix(8, at, on(bits, at));
        }
        fix(8, 7, on(bits, 6));
        fix(8, 8, on(bits, 7));
        fix(7, 8, on(bits, 8));
        for (int at = 9; at < 15; at++) {
            fix(14 - at, 8, on(bits, at));
        }
        for (int at = 0; at < 8; at++) {
            fix(size - 1 - at, 8, on(bits, at));
        }
        for (int at = 8; at < 15; at++) {
            fix(8, size - 15 + at, on(bits, at));
        }
        fix(8, size - 8, true);
    }

    private static boolean on(int bits, int at) {
        return ((bits >>> at) & 1) != 0;
    }

    private void fix(int x, int y, boolean on) {
        dark[y][x] = on;
        fixed[y][x] = true;
    }

    /** The bytes laid in the free cells. */
    private void place(byte[] bytes) {
        int[][] free = free();
        for (int at = 0; at < bytes.length * 8; at++) {
            dark[free[at][1]][free[at][0]] = ((bytes[at >>> 3] >>> (7 - (at & 7))) & 1) != 0;
        }
    }

    /** The free cells, across and down, in the order the bytes take them: two columns at a time from the right, up
     *  then down. */
    int[][] free() {
        int[][] free = new int[size * size][];
        int at = 0;
        for (int right = size - 1; right >= 1; right -= 2) {
            if (right == 6) {
                right = 5;
            }
            for (int step = 0; step < size; step++) {
                for (int j = 0; j < 2; j++) {
                    int x = right - j, y = ((right + 1) & 2) == 0 ? size - 1 - step : step;
                    if (!fixed[y][x]) {
                        free[at++] = new int[] {x, y};
                    }
                }
            }
        }
        return java.util.Arrays.copyOf(free, at);
    }

    /** Turns the free cells a mask names; twice is once undone. */
    void mask(int mask) {
        for (int y = 0; y < size; y++) {
            for (int x = 0; x < size; x++) {
                boolean turn;
                switch (mask) {
                    case 0: turn = (x + y) % 2 == 0; break;
                    case 1: turn = y % 2 == 0; break;
                    case 2: turn = x % 3 == 0; break;
                    case 3: turn = (x + y) % 3 == 0; break;
                    case 4: turn = (x / 3 + y / 2) % 2 == 0; break;
                    case 5: turn = x * y % 2 + x * y % 3 == 0; break;
                    case 6: turn = (x * y % 2 + x * y % 3) % 2 == 0; break;
                    default: turn = ((x + y) % 2 + x * y % 3) % 2 == 0; break;
                }
                dark[y][x] ^= turn && !fixed[y][x];
            }
        }
    }

    /** How hard a masked code is to read: long runs of one colour, and squares of one colour. */
    private int penalty() {
        int penalty = 0;
        for (int a = 0; a < size; a++) {
            int across = 1, down = 1;
            for (int b = 1; b < size; b++) {
                across = dark[a][b] == dark[a][b - 1] ? across + 1 : 1;
                down = dark[b][a] == dark[b - 1][a] ? down + 1 : 1;
                penalty += (across == 5 ? 3 : across > 5 ? 1 : 0) + (down == 5 ? 3 : down > 5 ? 1 : 0);
                if (a > 0 && dark[a][b] == dark[a][b - 1] && dark[a][b] == dark[a - 1][b]
                    && dark[a][b] == dark[a - 1][b - 1]) {
                    penalty += 3;
                }
            }
        }
        return penalty;
    }
}
