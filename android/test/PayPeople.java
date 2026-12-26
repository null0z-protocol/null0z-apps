package org.null0z.wallet;

import java.util.Arrays;
import java.util.List;

/** Checks what is done with a list of people: `java -ea org.null0z.wallet.PayPeople`. */
final class PayPeople {
    private static String shown(List<Payee> people) {
        StringBuilder shown = new StringBuilder();
        for (Payee one : people) {
            shown.append(one.to).append(one.units).append(one.memo).append(' ');
        }
        return shown.toString().trim();
    }

    private static void same(String is, String should) {
        if (!is.equals(should)) {
            throw new AssertionError(is + " in place of " + should);
        }
    }

    public static void main(String[] none) {
        List<Payee> people = Arrays.asList(new Payee("a", 5, "x"), new Payee("b", 7, ""), new Payee("c", 2, "z"));
        same(String.valueOf(Payee.total(people)), "14");
        same(shown(Payee.unpaid(people, 14)), "a5x b7 c2z");
        same(shown(Payee.unpaid(people, 9)), "b7 c2z");
        same(shown(Payee.unpaid(people, 4)), "b2 c2z");
        same(shown(Payee.unpaid(people, 2)), "c2z");
        same(shown(Payee.unpaid(people, 0)), "");
        same(String.valueOf(Payee.total(Arrays.asList(new Payee("a", Long.MAX_VALUE, ""), people.get(0)))), "-1");
        for (String open : new String[] {"nlz1q", " TNLZ1q", "rnlz1q"}) {
            same(open + Payee.open(open), open + "true");
        }
        same("" + Payee.open("nlzt0s5b") + Payee.open("null0z1q"), "falsefalse");
        System.out.println("people: ok");
    }
}
