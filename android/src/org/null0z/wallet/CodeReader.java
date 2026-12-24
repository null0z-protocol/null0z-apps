// Reads a QR code in a picture: ISO/IEC 18004, every version and level; numbers, letters and bytes, no kanji. The
// picture is grey, a byte a point. The three corner marks are found by their 1:1:3:1:1 runs, the fourth corner by the
// small mark near it, and the cells between through the plane they span; then the blocks are mended and read. A
// picture with no whole code gives null, whatever is in it.
package org.null0z.wallet;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** One picture being read. */
final class CodeReader {
    /** The marks looked at together, and the tries made with them, at most. */
    private static final int MARKS = 10, TRIES = 6;

    private final int wide, high;
    private final boolean[] dark;

    /** The text of the code in the picture, null if none can be read. */
    static String read(byte[] grey, int wide, int high) {
        return new CodeReader(grey, wide, high).text();
    }

    /** Dark is darker than the mean of the square around a point, an eighth of the picture's shorter side wide. */
    private CodeReader(byte[] grey, int wide, int high) {
        this.wide = wide;
        this.high = high;
        dark = new boolean[wide * high];
        int across = wide + 1, far = Math.max(8, Math.min(wide, high) / 16);
        int[] sums = new int[across * (high + 1)];
        for (int y = 0; y < high; y++) {
            for (int x = 0, line = 0; x < wide; x++) {
                line += grey[y * wide + x] & 0xff;
                sums[(y + 1) * across + x + 1] = sums[y * across + x + 1] + line;
            }
        }
        for (int y = 0; y < high; y++) {
            int top = Math.max(0, y - far) * across, foot = Math.min(high, y + far + 1) * across;
            for (int x = 0; x < wide; x++) {
                int left = Math.max(0, x - far), right = Math.min(wide, x + far + 1);
                int sum = sums[foot + right] - sums[foot + left] - sums[top + right] + sums[top + left];
                // A little under the mean, so an even patch is light and not a scatter of both.
                dark[y * wide + x] = (grey[y * wide + x] & 0xffL) * (right - left) * (foot - top) / across * 32
                    < sum * 31L;
            }
        }
    }

    /** A corner mark: its middle, the width of a cell in it, and the lines it was seen on. */
    private static final class Mark {
        double x, y, cell;
        int seen = 1;

        Mark(double x, double y, double cell) {
            this.x = x;
            this.y = y;
            this.cell = cell;
        }
    }

    private boolean dark(double x, double y) {
        int across = (int) Math.floor(x), down = (int) Math.floor(y);
        return across >= 0 && across < wide && down >= 0 && down < high && dark[down * wide + across];
    }

    private String text() {
        List<Mark> marks = marks();
        marks.sort((one, two) -> two.seen - one.seen);
        marks = marks.subList(0, Math.min(MARKS, marks.size()));
        List<Mark[]> corners = new ArrayList<>();
        for (int i = 0; i < marks.size(); i++) {
            for (int j = i + 1; j < marks.size(); j++) {
                for (int k = j + 1; k < marks.size(); k++) {
                    Mark[] three = cornered(marks.get(i), marks.get(j), marks.get(k));
                    if (askew(three) < 1) {
                        corners.add(three);
                    }
                }
            }
        }
        corners.sort((one, two) -> Double.compare(askew(one), askew(two)));
        for (Mark[] three : corners.subList(0, Math.min(TRIES, corners.size()))) {
            String text = between(three[0], three[1], three[2]);
            if (text != null) {
                return text;
            }
        }
        return null;
    }

    // The corner marks.

    private List<Mark> marks() {
        List<Mark> marks = new ArrayList<>();
        int[] runs = new int[5];
        for (int y = 0; y < high; y += 2) {
            Arrays.fill(runs, 0);
            boolean last = false;
            for (int x = 0; x <= wide; x++) {
                boolean now = x < wide && dark[y * wide + x];
                if (now == last && x < wide) {
                    runs[4]++;
                    continue;
                }
                // A dark run ended: five back may be a mark cut through its middle.
                if (last && ringed(runs)) {
                    middle(marks, x - runs[4] - runs[3] - runs[2] / 2.0, y + 0.5);
                }
                System.arraycopy(runs, 1, runs, 0, 4);
                runs[4] = 1;
                last = now;
            }
        }
        return marks;
    }

    /** Whether five runs are a mark's: one cell, one, three, one, one, each out by half a cell at most. */
    private static boolean ringed(int[] runs) {
        double cell = 0;
        for (int run : runs) {
            if (run == 0) {
                return false;
            }
            cell += run / 7.0;
        }
        for (int at = 0; at < 5; at++) {
            int cells = at == 2 ? 3 : 1;
            if (Math.abs(runs[at] - cells * cell) > cells * Math.max(cell * 0.5, 0.8)) {
                return false;
            }
        }
        return cell >= 1;
    }

    /** Adds the mark whose middle is near `x`, `y`, if the picture has one there read down, across and aslant. */
    private void middle(List<Mark> marks, double x, double y) {
        // The middle of a point, so what is counted from it in whole points is even to both sides.
        x = Math.floor(x) + 0.5;
        double[] down = through(x, y, 0, 1);
        if (down == null) {
            return;
        }
        double[] over = through(x, y + down[0], 1, 0);
        if (over == null || through(x + over[0], y + down[0], 1, 1) == null
            || Math.max(down[1], over[1]) > 1.6 * Math.min(down[1], over[1])) {
            return;
        }
        Mark mark = new Mark(x + over[0], y + down[0], (down[1] + over[1]) / 2);
        for (Mark other : marks) {
            if (Math.hypot(other.x - mark.x, other.y - mark.y) < 2 * other.cell && mark.cell < 1.5 * other.cell
                && other.cell < 1.5 * mark.cell) {
                other.x += (mark.x - other.x) / ++other.seen;
                other.y += (mark.y - other.y) / other.seen;
                other.cell += (mark.cell - other.cell) / other.seen;
                return;
            }
        }
        marks.add(mark);
    }

    /** How far along a line a mark's middle is from a point in its middle square, and its cell: null for no mark. */
    private double[] through(double x, double y, int dx, int dy) {
        if (!dark(x, y)) {
            return null;
        }
        int[] runs = new int[5];
        int ahead = 0, behind = 0;
        for (int side = -1; side <= 1; side += 2) {
            int at = side;
            for (int ring = 0; ring < 3; ring++) {
                int from = at;
                while (Math.abs(at) < wide + high && dark(x + at * dx, y + at * dy) == (ring != 1)
                    && (ring != 1 || within(x + at * dx, y + at * dy))) {
                    at += side;
                }
                runs[2 + side * ring] += Math.abs(at - from);
                if (ring == 0) {
                    ahead = side > 0 ? at : ahead;
                    behind = side < 0 ? at : behind;
                }
            }
        }
        runs[2]++;
        return ringed(runs) ? new double[] {(ahead + behind) / 2.0, Arrays.stream(runs).sum() / 7.0} : null;
    }

    private boolean within(double x, double y) {
        return x >= 0 && x < wide && y >= 0 && y < high;
    }

    /** Three marks as the corner, the one across from it and the one below, seen from the code's own side. */
    private static Mark[] cornered(Mark a, Mark b, Mark c) {
        double ab = far(a, b), bc = far(b, c), ca = far(c, a);
        Mark corner = ab >= bc && ab >= ca ? c : bc >= ca ? a : b;
        Mark one = corner == a ? b : a, two = corner == c ? b : c;
        double turn = (one.x - corner.x) * (two.y - corner.y) - (one.y - corner.y) * (two.x - corner.x);
        return turn > 0 ? new Mark[] {corner, one, two} : new Mark[] {corner, two, one};
    }

    private static double far(Mark one, Mark two) {
        return Math.hypot(one.x - two.x, one.y - two.y);
    }

    /** How little three marks look like a code's: sides of a length, a right angle and cells of a size give 0. */
    private static double askew(Mark[] three) {
        Mark corner = three[0], one = three[1], two = three[2];
        double across = far(corner, one), down = far(corner, two);
        double angle = ((one.x - corner.x) * (two.x - corner.x) + (one.y - corner.y) * (two.y - corner.y))
            / (across * down);
        double small = Math.min(corner.cell, Math.min(one.cell, two.cell));
        double large = Math.max(corner.cell, Math.max(one.cell, two.cell));
        // A code has 14 cells and more between its marks' middles.
        return Math.min(across, down) < 11 * small ? 1 : Math.abs(Math.log(across / down)) + Math.abs(angle)
            + Math.log(large / small) / 2;
    }

    // The cells between the marks.

    /** The code whose corner, right and lower marks these are. Its size is measured, then tried a step or more to
     *  each side, since a large code's cells are too small to count from its marks. */
    private String between(Mark corner, Mark right, Mark below) {
        double cells = (far(corner, right) / (outer(corner, right) + outer(right, corner))
            + far(corner, below) / (outer(corner, below) + outer(below, corner))) * 3.5 + 7;
        int near = (int) Math.round((cells - 17) / 4), reach = 1 + near / 8;
        List<double[]> tries = new ArrayList<>();
        for (int version = Math.max(1, near - reach); version <= Math.min(40, near + reach); version++) {
            int size = version * 4 + 17;
            double[] guess = guessed(size, corner, right, below);
            List<double[]> planes = new ArrayList<>(List.of(guess));
            for (double[] fourth : small(size, guess)) {
                planes.add(plane(size, corner, right, below, fourth));
            }
            for (double[] plane : planes) {
                if (plane != null) {
                    double[] with = Arrays.copyOf(plane, 10);
                    with[8] = version;
                    with[9] = timed(plane, size);
                    tries.add(with);
                }
            }
        }
        tries.sort((one, two) -> Double.compare(two[9], one[9]));
        for (double[] plane : tries.subList(0, Math.min(2 * TRIES, tries.size()))) {
            String text = plane[9] < 0.7 ? null : cells(plane, (int) plane[8]);
            if (text != null) {
                return text;
            }
        }
        return null;
    }

    /** From a mark's middle to its outer edge on the way to another, three cells and a half. */
    private double outer(Mark from, Mark to) {
        double length = far(from, to), dx = (to.x - from.x) / length, dy = (to.y - from.y) / length;
        double at = 0;
        for (int ring = 0; ring < 3; ring++) {
            while (at < length && dark(from.x + at * dx, from.y + at * dy) == (ring != 1)) {
                at += 0.25;
            }
        }
        return at;
    }

    /** The plane as the three marks tell it: where each is, and how far off from how large it is. A cell's side
     *  shrinks as the distance, and once more along the tilt, so its size as the power 3/2 of it. */
    private static double[] guessed(int size, Mark corner, Mark right, Mark below) {
        double[] made = new double[9];
        Mark[] three = {corner, right, below};
        double[][] at = new double[3][];
        for (int i = 0; i < 3; i++) {
            double off = Math.pow(three[i].cell / corner.cell, -2 / 3.0);
            at[i] = new double[] {three[i].x * off, three[i].y * off, off};
        }
        for (int i = 0; i < 3; i++) {
            made[3 * i] = (at[1][i] - at[0][i]) / (size - 7);
            made[3 * i + 1] = (at[2][i] - at[0][i]) / (size - 7);
            made[3 * i + 2] = at[0][i] - 3.5 * (made[3 * i] + made[3 * i + 1]);
        }
        for (int i = 0; i < 9; i++) {
            made[i] /= i < 8 ? made[8] : 1;
        }
        return Arrays.copyOf(made, 8);
    }

    /** Where in the picture a plane has the place `u`, `v` of the code, in cells. */
    private static double[] place(double[] plane, double u, double v) {
        double off = plane[6] * u + plane[7] * v + 1;
        return new double[] {(plane[0] * u + plane[1] * v + plane[2]) / off,
            (plane[3] * u + plane[4] * v + plane[5]) / off};
    }

    private boolean dark(double[] at) {
        return dark(at[0], at[1]);
    }

    /** Where the small mark by the fourth corner may be, around where `guess` has it: a large code has others like
     *  it there. */
    private List<double[]> small(int size, double[] guess) {
        List<double[]> found = new ArrayList<>();
        // Squares of growing width, a third of a cell apart, so the nearest is the first.
        for (int ring = 0; size > 21 && ring <= Math.max(24, size / 2) && found.size() < 4; ring++) {
            for (int i = -ring; i <= ring; i++) {
                for (int j = -ring; j <= ring; j += Math.abs(i) == ring ? 1 : 2 * ring) {
                    double u = size - 6.5 + i / 3.0, v = size - 6.5 + j / 3.0;
                    if (!dark(place(guess, u, v))) {
                        continue;
                    }
                    int alike = 0;
                    for (int cell = 0; cell < 25; cell++) {
                        int across = cell % 5 - 2, down = cell / 5 - 2;
                        alike += dark(place(guess, u + across, v + down))
                            == (Math.max(Math.abs(across), Math.abs(down)) != 1) ? 1 : 0;
                    }
                    if (alike < 22) {
                        continue;
                    }
                    double[] at = settled(guess, settled(guess, new double[] {u, v}));
                    if (found.stream().noneMatch(other -> Math.hypot(other[0] - at[0], other[1] - at[1]) < 2)) {
                        found.add(at);
                    }
                }
            }
        }
        found.replaceAll(at -> place(guess, at[0], at[1]));
        return found;
    }

    /** A place in a small mark's middle cell, moved to the middle of that cell. */
    private double[] settled(double[] guess, double[] from) {
        double[] at = from.clone();
        for (int way = 0; way < 2; way++) {
            for (int side = -1; side <= 1; side += 2) {
                double far = 0;
                while (far < 1 && dark(place(guess, from[0] + side * far * (1 - way), from[1] + side * far * way))) {
                    far += 0.05;
                }
                at[way] += side * far / 2;
            }
        }
        return at;
    }

    /** The plane that lays a code's cells on the picture: eight numbers, solved from the three marks' middles
     *  and the small one's. */
    private static double[] plane(int size, Mark corner, Mark right, Mark below, double[] fourth) {
        double near = 3.5, far = size - 3.5, last = size - 6.5;
        double[][] pairs = {{near, near, corner.x, corner.y}, {far, near, right.x, right.y},
            {near, far, below.x, below.y}, {last, last, fourth[0], fourth[1]}};
        double[][] rows = new double[8][];
        for (int at = 0; at < 4; at++) {
            double u = pairs[at][0], v = pairs[at][1], x = pairs[at][2], y = pairs[at][3];
            rows[2 * at] = new double[] {u, v, 1, 0, 0, 0, -u * x, -v * x, x};
            rows[2 * at + 1] = new double[] {0, 0, 0, u, v, 1, -u * y, -v * y, y};
        }
        for (int at = 0; at < 8; at++) {
            int best = at;
            for (int row = at + 1; row < 8; row++) {
                best = Math.abs(rows[row][at]) > Math.abs(rows[best][at]) ? row : best;
            }
            double[] lead = rows[best];
            rows[best] = rows[at];
            rows[at] = lead;
            if (Math.abs(lead[at]) < 1e-12) {
                return null;
            }
            for (int row = 0; row < 8; row++) {
                double times = row == at ? 0 : rows[row][at] / lead[at];
                for (int j = at; times != 0 && j < 9; j++) {
                    rows[row][j] -= times * lead[j];
                }
            }
        }
        double[] plane = new double[8];
        for (int at = 0; at < 8; at++) {
            plane[at] = rows[at][8] / rows[at][at];
        }
        return plane;
    }

    /** Whether the cell at `x`, `y` is dark in the picture. */
    private boolean cell(double[] plane, int x, int y) {
        return dark(place(plane, x + 0.5, y + 0.5));
    }

    /** How much of the two lines of cells in turn, that join the marks, is as it should be: about half for a size
     *  that is wrong. */
    private double timed(double[] plane, int size) {
        int right = 0;
        for (int at = 8; at < size - 8; at++) {
            right += cell(plane, at, 6) == (at % 2 == 0) ? 1 : 0;
            right += cell(plane, 6, at) == (at % 2 == 0) ? 1 : 0;
        }
        return right / (2.0 * (size - 16));
    }

    // From cells to text.

    private String cells(double[] plane, int version) {
        Code code = new Code(version);
        for (int y = 0; y < code.size; y++) {
            for (int x = 0; x < code.size; x++) {
                code.dark[y][x] = cell(plane, x, y);
            }
        }
        int[] seen = named(code);
        int level = 0, mask = 0, least = 4;
        for (int at = 0; at < 32; at++) {
            for (int bits : seen) {
                int off = Integer.bitCount(bits ^ Code.named(at / 8, at % 8));
                if (off < least) {
                    least = off;
                    level = at / 8;
                    mask = at % 8;
                }
            }
        }
        if (least == 4) {
            return null;
        }
        code.mask(mask);
        byte[] bytes = new byte[Code.raw(version) / 8];
        int[][] free = code.free();
        for (int at = 0; at < bytes.length * 8; at++) {
            bytes[at >>> 3] |= (byte) ((code.dark[free[at][1]][free[at][0]] ? 1 : 0) << (7 - (at & 7)));
        }
        byte[] data = mended(bytes, version, level);
        return data == null ? null : said(data, version);
    }

    /** The level and mask as each of their two places says them. */
    private static int[] named(Code code) {
        int one = 0, two = 0;
        for (int at = 0; at < 15; at++) {
            int near = at < 6 ? at : at < 8 ? at + 1 : 0;
            boolean first = at < 8 ? code.dark[near][8] : code.dark[8][at == 8 ? 7 : 14 - at];
            boolean second = at < 8 ? code.dark[8][code.size - 1 - at] : code.dark[code.size - 15 + at][8];
            one |= (first ? 1 : 0) << at;
            two |= (second ? 1 : 0) << at;
        }
        return new int[] {one, two};
    }

    /** The data of a code's bytes: unwoven into blocks, each mended. Null if one has more wrong than its checks can
     *  mend. */
    private static byte[] mended(byte[] woven, int version, int level) {
        int blocks = Code.BLOCKS[level][version - 1], checks = Code.CHECKS[level][version - 1];
        int small = blocks - woven.length % blocks, length = woven.length / blocks;
        byte[] data = new byte[woven.length - blocks * checks];
        for (int block = 0, to = 0; block < blocks; block++) {
            int held = length - checks + (block < small ? 0 : 1);
            int[] made = new int[held + checks];
            for (int at = 0; at < made.length; at++) {
                // A row of the weave has a byte of every block, but the last of the data, which only large ones have.
                int from = at < length - checks ? at * blocks + block
                    : at < held ? (length - checks) * blocks + block - small
                    : (length - checks) * blocks + blocks - small + (at - held) * blocks + block;
                made[at] = woven[from] & 0xff;
            }
            if (!mend(made, checks)) {
                return null;
            }
            for (int at = 0; at < held; at++) {
                data[to++] = (byte) made[at];
            }
        }
        return data;
    }

    /** Mends a Reed-Solomon block in place (Berlekamp and Massey for where, Forney for by how much). */
    private static boolean mend(int[] block, int checks) {
        int[] tells = new int[checks];
        boolean whole = true;
        for (int at = 0, root = 1; at < checks; at++, root = Code.times(root, 2)) {
            for (int value : block) {
                tells[at] = Code.times(tells[at], root) ^ value;
            }
            whole &= tells[at] == 0;
        }
        if (whole) {
            return true;
        }
        int[] where = new int[checks + 1], before = new int[checks + 1];
        where[0] = before[0] = 1;
        int wrong = 0;
        for (int at = 0, since = 1, last = 1; at < checks; at++) {
            int off = tells[at];
            for (int j = 1; j <= wrong; j++) {
                off ^= Code.times(where[j], tells[at - j]);
            }
            if (off == 0) {
                since++;
                continue;
            }
            int[] kept = where.clone();
            int times = Code.times(off, inverse(last));
            for (int j = since; j <= checks; j++) {
                where[j] ^= Code.times(times, before[j - since]);
            }
            if (2 * wrong <= at) {
                wrong = at + 1 - wrong;
                before = kept;
                last = off;
                since = 1;
            } else {
                since++;
            }
        }
        if (2 * wrong > checks) {
            return false;
        }
        int[] much = new int[checks];
        for (int at = 0; at < checks; at++) {
            for (int j = 0; j <= at; j++) {
                much[at] ^= Code.times(tells[at - j], where[j]);
            }
        }
        int found = 0;
        for (int at = 0, back = 1; at < block.length; at++, back = Code.times(back, inverse(2))) {
            // `back` is the inverse of the power of 2 that names the place `at` from the end.
            int zero = 0, slope = 0, value = 0;
            for (int j = checks; j >= 0; j--) {
                zero = Code.times(zero, back) ^ where[j];
            }
            if (zero != 0) {
                continue;
            }
            for (int j = checks - 1; j >= 0; j--) {
                value = Code.times(value, back) ^ much[j];
            }
            for (int j = checks; j >= 1; j--) {
                slope = Code.times(slope, back) ^ (j % 2 == 1 ? where[j] : 0);
            }
            if (slope == 0) {
                return false;
            }
            block[block.length - 1 - at] ^= Code.times(Code.times(value, inverse(slope)), inverse(back));
            found++;
        }
        return found == wrong;
    }

    /** One over `x` in the code's field, `x` to the 254th. */
    private static int inverse(int x) {
        int made = 1;
        for (int at = 0; at < 7; at++) {
            x = Code.times(x, x);
            made = Code.times(made, x);
        }
        return made;
    }

    /** The text of the data's parts, each a mode, a count and what it holds. Null for a part of another kind. */
    private static String said(byte[] data, int version) {
        java.io.ByteArrayOutputStream text = new java.io.ByteArrayOutputStream();
        int[] bit = {0};
        int wider = version < 10 ? 0 : version < 27 ? 1 : 2;
        while (data.length * 8 - bit[0] >= 4) {
            int mode = take(data, bit, 4);
            if (mode == 0) {
                break;
            }
            if (mode == 7) {
                // The bytes' alphabet, in one byte or more; they are read as UTF-8 whatever it says.
                int first = take(data, bit, 8);
                take(data, bit, first < 128 ? 0 : first < 192 ? 8 : 16);
                continue;
            }
            int count = mode == 1 ? take(data, bit, 10 + 2 * wider) : mode == 2 ? take(data, bit, 9 + 2 * wider)
                : mode == 4 ? take(data, bit, wider == 0 ? 8 : 16) : -1;
            long bits = mode == 1 ? count / 3 * 10L + (count % 3 == 0 ? 0 : count % 3 * 3 + 1)
                : mode == 2 ? count / 2 * 11L + count % 2 * 6 : count * 8L;
            if (count < 0 || bits > data.length * 8L - bit[0]) {
                return null;
            }
            while (count > 0) {
                int at = mode == 4 ? 1 : Math.min(count, mode == 1 ? 3 : 2);
                int value = take(data, bit, mode == 4 ? 8 : mode == 1 ? at * 3 + 1 : at == 2 ? 11 : 6);
                if (value >= (mode == 4 ? 256 : mode == 1 ? (int) Math.pow(10, at) : at == 2 ? 2025 : 45)) {
                    return null;
                }
                if (mode == 4) {
                    text.write(value);
                } else {
                    int base = mode == 1 ? 10 : 45;
                    for (int over = (int) Math.pow(base, at - 1); over > 0; over /= base) {
                        text.write(Code.LETTERS.charAt(value / over % base));
                    }
                }
                count -= at;
            }
        }
        return new String(text.toByteArray(), StandardCharsets.UTF_8);
    }

    /** The next `bits` of the data; those past its end are 0. */
    private static int take(byte[] data, int[] bit, int bits) {
        int value = 0;
        for (int at = 0; at < bits; at++, bit[0]++) {
            int from = bit[0] >>> 3;
            value = value << 1 | (from < data.length ? data[from] >>> (7 - (bit[0] & 7)) & 1 : 0);
        }
        return value;
    }
}
