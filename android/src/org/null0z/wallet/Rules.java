package org.null0z.wallet;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Typeface;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The private contracts the wallet follows: what each holds and its rule, shown whole before anything is paid into it;
 * a payment in, a call, and what comes back. A rule's words are its maker's, so they show as the rule's and nowhere
 * else: the app names a contract by its number.
 */
final class Rules {
    private final Main main;
    private final Items items;

    Rules(Main main) {
        this.main = main;
        items = new Items(main);
    }

    /** The contracts followed, and what was paid into one and comes back. */
    void list() {
        main.open(Main.OFF);
        main.back = main::home;
        main.page.addView(main.title("rules.title"));
        main.page.addView(main.plain("rules.add", v -> add("")), main.gap(16));
        LinearLayout lists = new LinearLayout(main);
        lists.setOrientation(LinearLayout.VERTICAL);
        main.page.addView(lists);
        main.again = () -> main.wallet.ask("rule-list", (ok, code, message) -> {
            if (ok == null) {
                if (lists.getChildCount() == 0) {
                    lists.addView(main.note("home.reading"), main.gap(20));
                }
                return;
            }
            lists.removeAllViews();
            for (JSONObject of : each(ok, "contracts")) {
                LinearLayout card = main.card();
                card.addView(main.text(name(of), 15, main.ink()));
                List<String> held = new ArrayList<>();
                for (JSONObject sum : each(of, "holds")) {
                    held.add(sum(sum));
                }
                card.addView(main.text(held.isEmpty() ? main.word("rules.empty") : String.join(" \u00b7 ", held), 13,
                    main.dim()), main.gap(3));
                card.setOnClickListener(v -> one(of));
                lists.addView(card, main.gap(16));
            }
            List<JSONObject> backs = each(ok, "backs");
            if (!backs.isEmpty()) {
                lists.addView(main.cap("rules.backs"), main.gap(24));
            }
            for (JSONObject back : backs) {
                LinearLayout card = main.card();
                main.line(card, "items.what", sum(back));
                main.line(card, "rules.from", String.valueOf(back.optLong("height")));
                if (back.optBoolean("waits")) {
                    card.addView(main.text(main.word("activity.state.waiting"), 13, main.dim()), main.gap(12));
                } else if (main.block() >= back.optLong("height")) {
                    card.addView(main.plain("rules.take", v -> take(back)), main.gap(14));
                }
                lists.addView(card, main.gap(8));
            }
            if (lists.getChildCount() == 0) {
                lists.addView(main.note("rules.none"), main.gap(20));
            }
        });
        main.again.run();
    }

    private String name(JSONObject of) {
        return main.said("rules.one", "n", String.valueOf(of.optLong("number")));
    }

    /** The coins of a sum and what lies beside them. */
    private String sum(JSONObject of) {
        JSONObject thing = of.optJSONObject("thing");
        return nlz(of.optLong("coins")) + (thing == null ? "" : " + " + items.name(thing));
    }

    private String nlz(long units) {
        return Main.coins(units) + " " + main.word("unit.nlz");
    }

    /** One contract: this wallet's name in it, what it holds, what can be done with it, and its rule whole. */
    private void one(JSONObject of) {
        main.open(Main.OFF);
        main.back = this::list;
        TextView title = main.title("rules.title");
        title.setText(name(of));
        main.page.addView(title);
        List<JSONObject> held = each(of, "holds");
        for (JSONObject sum : held) {
            main.page.addView(held(sum), main.gap(16));
        }
        if (held.isEmpty()) {
            main.page.addView(main.note("rules.empty"), main.gap(16));
        }
        main.error = main.text("", 14, main.warn());
        main.page.addView(main.error, main.gap(8));
        // A call takes the first of what it holds, and one on its way is not called again.
        if (!held.isEmpty() && !held.get(0).optBoolean("waits")) {
            main.page.addView(main.act("rules.call", v -> words(of, names -> call(of, held.get(0), names))), main.gap(8));
        }
        main.page.addView(main.plain("rules.pay", v -> words(of, names -> pay(of, names))), main.gap(8));
        main.page.addView(main.plain("rules.copy", v -> main.wallet.ask("rule-file", (ok, code, message) -> {
            if (ok == null) {
                main.wrong(main.why(code, message));
            } else {
                copied((TextView) v, ok.optString("text"));
            }
        }, "number", of.optLong("number"))), main.gap(8));
        main.page.addView(main.note("rules.copy.seen"), main.gap(8));
        main.page.addView(main.cap("rules.mine"), main.gap(24));
        main.page.addView(mono(of.optString("own")), main.gap(8));
        main.page.addView(main.plain("rules.mine.copy", v -> copied((TextView) v, of.optString("own"))), main.gap(8));
        rule(of.optString("rule"));
    }

    /** The rule as it is, every letter of it. */
    private void rule(String text) {
        main.page.addView(main.cap("rules.rule"), main.gap(24));
        LinearLayout card = main.card();
        card.addView(mono(text));
        main.page.addView(card, main.gap(8));
    }

    /**
     * A sum a contract holds: its coins, the words of its state, and who can take it back and from when, whatever the
     * rule says. That stands on every sum: one whose payer can take it back at once is what a buyer has to see.
     */
    private LinearLayout held(JSONObject sum) {
        LinearLayout card = main.card();
        main.line(card, "rules.holds", sum(sum));
        JSONObject thing = sum.optJSONObject("thing"), back = sum.optJSONObject("back");
        if (thing != null && Items.known(thing)) {
            main.line(card, "items.issuer", thing.optString("issuer"));
        }
        for (JSONObject word : each(sum, "state")) {
            main.line(card, word.optString("name"),
                word.optBoolean("own") ? main.word("rules.you") : Main.cut(word.optString("value")));
        }
        if (back != null) {
            long height = back.optLong("height");
            main.line(card, "rules.back", main.word(back.optBoolean("own") ? "rules.you" : "rules.payer"));
            main.line(card, "rules.from", main.block() >= height ? main.word("rules.now") : String.valueOf(height));
        }
        for (String mark : marks(sum.optBoolean("paid_in"), sum.optBoolean("waits"))) {
            card.addView(main.text(main.word(mark), 13, main.dim()), main.gap(12));
        }
        return card;
    }

    /**
     * What stands under a sum: that someone paid it in, and no call left it so, and that a payment on its way takes it.
     * Where it was not surely paid in nothing is known of that, and nothing is said.
     */
    static List<String> marks(boolean paidIn, boolean waits) {
        List<String> marks = new ArrayList<>();
        if (paidIn) {
            marks.add("rules.paid");
        }
        if (waits) {
            marks.add("activity.state.waiting");
        }
        return marks;
    }

    // A contract followed: another's, or one made of a rule.

    private void add(String brought) {
        main.open(Main.OFF);
        main.back = this::list;
        main.page.addView(main.title("rules.add"));
        EditText typed = main.field(main.page, "rules.text", false);
        typed.setInputType(typed.getInputType() | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        typed.setMaxLines(12);
        typed.setText(brought);
        reads("send.review", () -> {
            String text = typed.getText().toString();
            main.wallet.ask("rule-read", (ok, code, message) -> {
                if (ok == null) {
                    main.wrong("rule".equals(code) ? main.word("rules.wrong") + "\n" + message : main.why(code, message));
                } else {
                    follow(ok, text);
                }
            }, "text", text);
            return null;
        });
    }

    /** The rule read back whole before it is followed or made a contract of. */
    private void follow(JSONObject read, String text) {
        boolean contract = read.optBoolean("contract");
        String title = contract ? "rules.join" : "rules.new";
        main.frame(-1);
        main.back = () -> add(text);
        main.page.addView(main.title(title), main.gap(8));
        rule(read.optString("rule"));
        EditText typed = main.field(main.page, "send.passphrase", true);
        main.error = main.text("", 14, main.warn());
        main.page.addView(main.error, main.gap(12));
        main.buttons(main.plain("first.back", v -> add(text)), main.act(title, v -> {
            if (typed.length() == 0) {
                main.wrong(main.word("send.review.fix"));
                return;
            }
            main.wallet.ask(contract ? "rule-join" : "rule-new", (ok, code, message) -> main.after(() -> {
                if (ok == null) {
                    main.wrong(main.why(code, message));
                } else {
                    list();
                }
            }), "passphrase", Main.taken(typed), contract ? "text" : "rule", text);
        }));
    }

    // What is paid in and what is called: a form of the rule's own words, then what it would do.

    /** The names of the words a rule keeps and of those it is told. */
    private interface Named {
        void read(JSONObject names);
    }

    private void words(JSONObject of, Named then) {
        main.wallet.ask("rule-read", (ok, code, message) -> {
            if (ok == null) {
                main.wrong(main.why(code, message));
            } else {
                then.read(ok);
            }
        }, "text", of.optString("rule"));
    }

    private void pay(JSONObject of, JSONObject names) {
        form(of, "rules.pay");
        EditText coins = amount("send.amount"), until = main.field(main.page, "rules.until", false);
        until.setInputType(InputType.TYPE_CLASS_NUMBER);
        if (main.block() >= 0) {
            until.setHint(main.word("state.block") + " " + main.block());
        }
        Map<String, EditText> set = typed(names, "state", null);
        Brought brought = new Brought();
        reads("send.review", () -> {
            Long units = Main.units(coins.getText().toString());
            if (units == null || until.length() == 0 || until.length() > 15 || full(set).length() < set.size()) {
                return main.word("send.review.fix");
            }
            List<Object> asked = new ArrayList<>(Arrays.asList("number", of.optLong("number"), "coins", units, "height",
                Long.parseLong(until.getText().toString())));
            brought.into(asked);
            put(asked, "set", full(set));
            review("rules.pay", "rule-pay", () -> pay(of, names), asked.toArray());
            return null;
        });
    }

    /** A call: what is left empty stays as it is. */
    private void call(JSONObject of, JSONObject sum, JSONObject names) {
        form(of, "rules.call");
        main.page.addView(held(sum), main.gap(16));
        boolean[] ends = {false};
        TextView end = main.plain("rules.goes", v -> {
            ends[0] = !ends[0];
            ((TextView) v).setText(main.word(ends[0] ? "rules.ends" : "rules.goes"));
        });
        main.page.addView(end, main.gap(16));
        boolean thing = !sum.isNull("thing");
        EditText stays = amount("rules.stays");
        stays.setHint(Main.coins(sum.optLong("coins")));
        EditText holds = thing ? amount("rules.much") : null;
        Map<String, EditText> set = typed(names, "state", sum);
        Map<String, EditText> tell = typed(names, "told", null);
        EditText to = main.field(main.page, "rules.to", false), coins = amount("rules.coins");
        EditText gives = thing ? amount("rules.gives") : null;
        Brought brought = new Brought();
        reads("send.review", () -> {
            Long left = Main.units(stays.getText().toString()), paid = Main.units(coins.getText().toString());
            String address = to.getText().toString().trim();
            boolean none = address.isEmpty(), gift = gives != null && gives.length() > 0;
            if (left == null && stays.length() > 0 || paid == null && coins.length() > 0
                || none && (paid != null || gift) || !none && paid == null && !gift || full(tell).length() < tell.size()) {
                return main.word("send.review.fix");
            }
            if (Payee.open(address)) {
                return main.word("items.give.private");
            }
            List<Object> asked = new ArrayList<>(Arrays.asList("number", of.optLong("number")));
            if (left != null) {
                asked.addAll(Arrays.asList("stays", left));
            }
            if (holds != null && holds.length() > 0) {
                asked.addAll(Arrays.asList("holds", holds.getText().toString()));
            }
            if (ends[0]) {
                asked.addAll(Arrays.asList("ends", true));
            }
            if (!none) {
                Map<String, Object> payee = new LinkedHashMap<>();
                payee.put("address", address);
                payee.put("coins", paid == null ? 0 : paid);
                if (gift) {
                    payee.put("much", gives.getText().toString());
                }
                put(asked, "to", new JSONObject(payee));
            }
            brought.into(asked);
            put(asked, "set", full(set));
            put(asked, "tell", full(tell));
            review("rules.call", "rule-call", () -> call(of, sum, names), asked.toArray());
            return null;
        });
    }

    /** A field for each of the words `names` lists under `kind`, those of `sum` as they are now for its hint. */
    private Map<String, EditText> typed(JSONObject names, String kind, JSONObject sum) {
        Map<String, EditText> fields = new LinkedHashMap<>();
        JSONArray all = names.optJSONArray(kind);
        List<JSONObject> now = sum == null ? new ArrayList<>() : each(sum, "state");
        for (int at = 0; all != null && at < all.length(); at++) {
            EditText field = main.field(main.page, all.optString(at), false);
            field.setHint(at < now.size() ? now.get(at).optBoolean("own") ? main.word("rules.you")
                : Main.cut(now.get(at).optString("value")) : main.word("rules.word"));
            fields.put(all.optString(at), field);
        }
        return fields;
    }

    /** The fields with something in them, by name. */
    private static JSONObject full(Map<String, EditText> fields) {
        Map<String, String> full = new LinkedHashMap<>();
        fields.forEach((name, field) -> {
            String typed = field.getText().toString().trim();
            if (!typed.isEmpty()) {
                full.put(name, typed);
            }
        });
        return new JSONObject(full);
    }

    private static void put(List<Object> asked, String name, JSONObject value) {
        if (value.length() > 0) {
            asked.addAll(Arrays.asList(name, value));
        }
    }

    /** The token or NFT of the private balance that goes with a payment or a call: none, until one is chosen. */
    private final class Brought {
        private final List<JSONObject> own = new ArrayList<>();
        private int at = -1;
        private EditText much;

        Brought() {
            LinearLayout place = new LinearLayout(main);
            place.setOrientation(LinearLayout.VERTICAL);
            main.page.addView(place);
            main.wallet.ask("items", (ok, code, message) -> {
                for (JSONObject item : ok == null ? new ArrayList<JSONObject>() : each(ok, "private")) {
                    if (Items.known(item) && item.isNull("price") && !item.optBoolean("waits")) {
                        own.add(item);
                    }
                }
                if (own.isEmpty()) {
                    return;
                }
                place.addView(main.cap("rules.with"), main.gap(16));
                LinearLayout part = new LinearLayout(main);
                part.setOrientation(LinearLayout.VERTICAL);
                place.addView(main.plain("rules.nothing", v -> {
                    at = at + 1 < own.size() ? at + 1 : -1;
                    ((TextView) v).setText(at < 0 ? main.word("rules.nothing") : items.name(own.get(at)));
                    part.removeAllViews();
                    much = at < 0 || own.get(at).optJSONObject("token") == null ? null
                        : main.field(part, "send.amount", false);
                    if (much != null) {
                        much.setText(own.get(at).optString("much"));
                    }
                }), main.gap(8));
                place.addView(part);
            }, "from", 0L, "count", 50L);
        }

        void into(List<Object> asked) {
            if (at >= 0) {
                asked.addAll(Arrays.asList("item", own.get(at).optLong("place")));
                if (much != null && much.length() > 0) {
                    asked.addAll(Arrays.asList("much", much.getText().toString().trim()));
                }
            }
        }
    }

    /** What `call` would do: each condition of the rule, what the contract holds then, and the passphrase if all hold. */
    private void review(String title, String call, Runnable form, Object... fields) {
        main.frame(-1);
        main.back = form;
        main.page.addView(main.title(title), main.gap(8));
        LinearLayout told = new LinearLayout(main);
        told.setOrientation(LinearLayout.VERTICAL);
        main.page.addView(told);
        main.error = main.text("", 14, main.warn());
        main.page.addView(main.error, main.gap(12));
        main.foot.addView(main.plain("first.back", v -> form.run()));
        main.wallet.ask("rule-ask", (ok, code, message) -> {
            if (ok == null) {
                main.wrong(main.why(code, message));
                return;
            }
            boolean allowed = true;
            List<JSONObject> needs = each(ok, "needs");
            if (!needs.isEmpty()) {
                told.addView(main.cap("rules.needs"), main.gap(16));
            }
            for (JSONObject need : needs) {
                boolean holds = need.optBoolean("holds");
                allowed &= holds;
                LinearLayout card = main.card();
                card.addView(mono(need.optString("says")));
                card.addView(main.text(main.word(holds ? "rules.met" : "rules.unmet"), 13,
                    holds ? main.dim() : main.warn()), main.gap(8));
                told.addView(card, main.gap(8));
            }
            told.addView(main.cap("rules.then"), main.gap(24));
            JSONObject then = ok.optJSONObject("then");
            told.addView(then == null ? main.note("rules.ends") : held(then), main.gap(8));
            LinearLayout cost = main.card();
            for (int at = 0; at < fields.length; at += 2) {
                if ("coins".equals(fields[at])) {
                    main.line(cost, "send.amount", nlz((Long) fields[at + 1]));
                } else if ("height".equals(fields[at])) {
                    main.line(cost, "rules.until", String.valueOf(fields[at + 1]));
                } else if ("to".equals(fields[at])) {
                    JSONObject to = (JSONObject) fields[at + 1];
                    main.line(cost, "send.to", Main.cut(to.optString("address")));
                    main.line(cost, "rules.coins", nlz(to.optLong("coins")));
                    if (to.has("much")) {
                        main.line(cost, "rules.gives", to.optString("much"));
                    }
                }
            }
            main.line(cost, "send.fee", nlz(ok.optLong("fee")));
            told.addView(cost, main.gap(16));
            if (allowed) {
                sends(told, title, call, form, fields);
            }
        }, Items.with(fields, "for", call));
    }

    /** The passphrase, and the button that sends `call`. */
    private void sends(LinearLayout into, String title, String call, Runnable form, Object... fields) {
        EditText typed = main.field(into, "send.passphrase", true);
        main.foot.removeAllViews();
        main.buttons(main.plain("first.back", v -> form.run()), main.act(title, v -> {
            if (typed.length() == 0) {
                main.wrong(main.word("send.review.fix"));
                return;
            }
            Object[] asked = Items.with(fields, "passphrase", Main.taken(typed));
            main.working();
            main.wallet.ask(call, (ok, code, message) -> main.after(() ->
                main.finished(ok, code, main.why(code, message), form)), asked);
        }));
    }

    /** What was paid in and nobody has taken, back into the private balance. */
    private void take(JSONObject back) {
        main.frame(-1);
        main.back = this::list;
        main.page.addView(main.title("rules.take"), main.gap(8));
        LinearLayout card = main.card();
        main.line(card, "items.what", sum(back));
        TextView fee = main.line(card, "send.fee", "\u2026");
        main.page.addView(card, main.gap(16));
        main.error = main.text("", 14, main.warn());
        main.page.addView(main.error, main.gap(12));
        main.foot.addView(main.plain("first.back", v -> list()));
        Object[] fields = {"place", back.optLong("place")};
        main.wallet.ask("fee", (ok, code, message) -> {
            if (ok == null) {
                main.wrong(main.why(code, message));
                return;
            }
            fee.setText(nlz(ok.optLong("fee")));
            sends(main.page, "rules.take", "rule-back", () -> take(back), fields);
        }, Items.with(fields, "for", "rule-back"));
    }

    // The parts of these pages.

    private void form(JSONObject of, String title) {
        main.open(Main.OFF);
        main.back = () -> one(of);
        main.page.addView(main.title(title));
        main.page.addView(main.text(name(of), 14, main.dim()), main.gap(6));
    }

    private EditText amount(String label) {
        EditText typed = main.field(main.page, label, false);
        typed.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL);
        return typed;
    }

    /** What reads a form: it goes on and gives null, or gives what is wrong. */
    private interface Reads {
        String wrong();
    }

    private void reads(String button, Reads form) {
        main.error = main.text("", 14, main.warn());
        main.page.addView(main.error, main.gap(12));
        main.foot.setVisibility(View.VISIBLE);
        main.foot.addView(main.act(button, v -> {
            String wrong = form.wrong();
            if (wrong != null) {
                main.wrong(wrong);
            }
        }));
    }

    private TextView mono(String shown) {
        TextView text = main.text(shown, 13, main.ink());
        text.setTypeface(Typeface.MONOSPACE);
        return text;
    }

    private void copied(TextView button, String text) {
        ClipboardManager board = (ClipboardManager) main.getSystemService(Context.CLIPBOARD_SERVICE);
        board.setPrimaryClip(ClipData.newPlainText(main.word("rules.title"), text));
        button.setText(main.word("receive.copied"));
        button.setGravity(Gravity.CENTER);
    }

    private static List<JSONObject> each(JSONObject of, String name) {
        List<JSONObject> each = new ArrayList<>();
        JSONArray all = of.optJSONArray(name);
        for (int at = 0; all != null && at < all.length(); at++) {
            each.add(all.optJSONObject(at));
        }
        return each;
    }
}
