package org.null0z.wallet;

import java.util.ArrayList;
import java.util.List;

/** One a payment pays: an address, how many units and the memo; and what is done with a list of them. */
final class Payee {
    /** The most one payment pays: a transaction's 16 notes less the change. */
    static final int MOST = 15;

    final String to, memo;
    final long units;

    Payee(String to, long units, String memo) {
        this.to = to;
        this.units = units;
        this.memo = memo;
    }

    /** Whether `address` is a public one, which is on no list: the wallet pays it alone. */
    static boolean open(String address) {
        String low = address.trim().toLowerCase(java.util.Locale.ROOT);
        return low.startsWith("nlz1") || low.startsWith("tnlz1") || low.startsWith("rnlz1");
    }

    /** What `people` are paid together, or -1 if that is more than an amount holds. */
    static long total(List<Payee> people) {
        long all = 0;
        for (Payee one : people) {
            all += one.units;
            if (all < 0) {
                return -1;
            }
        }
        return all;
    }

    /**
     * Those of `people` still to pay when `left` units are: a payment in several transactions pays them in their
     * order, so they are the last ones, the first of these perhaps paid in part.
     */
    static List<Payee> unpaid(List<Payee> people, long left) {
        List<Payee> rest = new ArrayList<>();
        for (int at = people.size() - 1; at >= 0 && left > 0; at--) {
            Payee one = people.get(at);
            rest.add(0, one.units <= left ? one : new Payee(one.to, left, one.memo));
            left -= Math.min(left, one.units);
        }
        return rest;
    }
}
