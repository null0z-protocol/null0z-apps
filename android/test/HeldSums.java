package org.null0z.wallet;

/** Checks what stands under a sum a contract holds: `java -ea org.null0z.wallet.HeldSums`. */
final class HeldSums {
    private static void same(Object is, String should) {
        if (!is.toString().equals(should)) {
            throw new AssertionError(is + " in place of " + should);
        }
    }

    public static void main(String[] none) {
        same(Rules.marks(true, false), "[rules.paid]");
        same(Rules.marks(true, true), "[rules.paid, activity.state.waiting]");
        same(Rules.marks(false, true), "[activity.state.waiting]");
        same(Rules.marks(false, false), "[]");
        System.out.println("sums: ok");
    }
}
