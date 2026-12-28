package org.null0z.wallet;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Typeface;
import android.text.Editable;
import android.text.InputType;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The tokens and NFTs of the wallet, private and public: their list, one of them, and what is done with it. Of what a
 * maker wrote a token's name shows, and in a card of its own what an NFT's card says beside its picture; never without
 * the issuer's address, since anyone can name a token NLZ.
 */
final class Items {
    /** How many of each kind are asked for at a time. */
    private static final long PART = 50;

    private final Main main;

    Items(Main main) {
        this.main = main;
    }

    /** The three lists: in the private balance, in the public one, and those for sale in public. */
    void list() {
        list(PART);
    }

    private void list(long count) {
        main.open(Main.OFF);
        main.back = main::home;
        main.page.addView(main.title("items.title"));
        main.page.addView(main.plain("items.buy", v -> buy("")), main.gap(16));
        LinearLayout lists = new LinearLayout(main);
        lists.setOrientation(LinearLayout.VERTICAL);
        main.page.addView(lists);
        main.again = () -> main.wallet.ask("items", (ok, code, message) -> {
            if (ok == null) {
                if (lists.getChildCount() == 0) {
                    lists.addView(main.note("home.reading"), main.gap(20));
                }
                return;
            }
            lists.removeAllViews();
            JSONObject of = ok.optJSONObject("of");
            boolean more = false;
            for (String[] kind : new String[][] {
                {"private", "balance.private"}, {"items", "balance.public"}, {"offers", "items.offers"}}) {
                JSONArray held = ok.optJSONArray(kind[0]);
                if (held == null || held.length() == 0) {
                    continue;
                }
                more |= of != null && of.optLong(kind[0]) > held.length();
                lists.addView(main.cap(kind[1]), main.gap(24));
                LinearLayout rows = main.card();
                rows.setPadding(0, 0, 0, 0);
                for (int at = 0; at < held.length(); at++) {
                    rows.addView(row(kind[0], held.optJSONObject(at), at > 0));
                }
                lists.addView(rows, main.gap(8));
            }
            if (lists.getChildCount() == 0) {
                lists.addView(main.note("items.none"), main.gap(20));
            }
            if (more) {
                lists.addView(main.plain("items.more", v -> list(count + PART)), main.gap(16));
            }
        }, "from", 0L, "count", count);
        main.again.run();
    }

    private View row(String kind, JSONObject item, boolean ruled) {
        LinearLayout row = new LinearLayout(main);
        row.setOrientation(LinearLayout.VERTICAL);
        if (ruled) {
            View rule = new View(main);
            rule.setBackgroundColor(main.edge());
            row.addView(rule, new LinearLayout.LayoutParams(-1, main.dp(1)));
        }
        LinearLayout said = new LinearLayout(main);
        said.setOrientation(LinearLayout.VERTICAL);
        said.setPadding(main.dp(16), main.dp(13), main.dp(16), main.dp(13));
        said.addView(main.text(name(item), 15, main.ink()));
        List<String> under = new ArrayList<>();
        if (known(item)) {
            under.add(Main.cut(item.optString("issuer")));
        }
        for (String more : new String[] {item.optString("marks"), standing(item)}) {
            if (!more.isEmpty()) {
                under.add(more);
            }
        }
        if (!under.isEmpty()) {
            said.addView(main.text(String.join(" \u00b7 ", under), 13, main.dim()), main.gap(3));
        }
        Picture seen = main.pictures.get(item.optString("object"));
        if (seen == null || seen.drawn == null) {
            row.addView(said);
        } else {
            LinearLayout beside = new LinearLayout(main);
            beside.setGravity(Gravity.CENTER_VERTICAL);
            beside.setPadding(main.dp(16), 0, 0, 0);
            beside.addView(drawn(seen, item), new LinearLayout.LayoutParams(main.dp(40), main.dp(40)));
            beside.addView(said, new LinearLayout.LayoutParams(0, -2, 1));
            row.addView(beside);
        }
        row.setOnClickListener(v -> one(kind, item));
        return row;
    }

    private ImageView drawn(Picture seen, JSONObject item) {
        ImageView drawn = new ImageView(main);
        drawn.setImageBitmap(seen.drawn);
        drawn.setContentDescription(name(item));
        return drawn;
    }

    /**
     * Puts the picture of an NFT into `into`, with what its card says under it, or the button that has it fetched,
     * which names the site asked: that site learns that someone looks at it, so nothing is asked of it before.
     */
    private void picture(LinearLayout into, JSONObject item) {
        into.removeAllViews();
        Picture seen = main.pictures.get(item.optString("object"));
        if (seen == Picture.ASKED) {
            into.addView(main.note("items.picture.asked"));
            return;
        }
        if (seen == null || seen == Picture.NOTHING) {
            if (seen != null) {
                into.addView(main.note("items.picture.none"));
            }
            TextView load = main.plain("items.picture.load", v -> fetch(into, item));
            load.setText(main.said("items.picture.load", "site", site(item)));
            into.addView(load, main.gap(seen == null ? 0 : 8));
            return;
        }
        LinearLayout card = main.card();
        if (seen.drawn != null) {
            card.addView(drawn(seen, item), new LinearLayout.LayoutParams(-1, main.dp(260)));
        }
        TextView called = main.text(seen.says[0], 15, main.ink());
        called.setTypeface(Typeface.DEFAULT_BOLD);
        called.setSingleLine();
        called.setEllipsize(TextUtils.TruncateAt.END);
        card.addView(called, main.gap(seen.drawn == null ? 0 : 12));
        for (int more = 1; more < seen.says.length; more++) {
            if (!seen.says[more].isEmpty()) {
                card.addView(main.text(seen.says[more], 13, main.dim()), main.gap(6));
            }
        }
        into.addView(card);
    }

    private void fetch(LinearLayout into, JSONObject item) {
        String data = item.optString("object");
        main.pictures.put(data, Picture.ASKED);
        picture(into, item);
        String from = item.optJSONObject("nft").optString("from");
        Picture.look(main, data, from, Math.min(main.dp(300), 1024), seen -> {
            // The wallet may have been locked meanwhile, and then nothing is kept of what was looked at.
            if (main.pictures.get(data) == Picture.ASKED) {
                main.pictures.put(data, seen);
                picture(into, item);
            }
        });
    }

    /** The site an NFT's files are at, or nothing. */
    private static String site(JSONObject item) {
        JSONObject nft = item.optJSONObject("nft");
        String[] from = nft == null ? new String[0] : nft.optString("from").split("/");
        return from.length < 3 ? "" : from[2];
    }

    /** Whether the wallet knows what `item` is: a note's thing may have to be read first. */
    static boolean known(JSONObject item) {
        return !item.isNull("issuer") && !item.optString("issuer").isEmpty();
    }

    /** What `item` is: how much of a token and its name, or an NFT by its number. */
    String name(JSONObject item) {
        JSONObject token = item.optJSONObject("token"), nft = item.optJSONObject("nft");
        if (!known(item)) {
            return main.word("items.unknown");
        }
        if (token != null) {
            return (item.optString("much", token.optString("amount")) + " " + token.optString("name")).trim();
        }
        return nft == null || nft.isNull("number") ? main.word("items.nft")
            : main.said("activity.thing.nft", "number", nft.optString("number"));
    }

    /** That it is on its way, or what it is for sale for. */
    private String standing(JSONObject item) {
        return item.optBoolean("waits") ? main.word("activity.state.waiting")
            : item.isNull("price") ? "" : main.said("items.for", "price", Main.coins(item.optLong("price")));
    }

    /** One of them: what it is, and the buttons for what can be done with it now. */
    private void one(String kind, JSONObject item) {
        main.open(Main.OFF);
        main.back = this::list;
        TextView title = main.title("items.title");
        title.setText(name(item));
        main.page.addView(title);
        main.page.addView(what(item, "items".equals(kind) ? "balance.public" : "private".equals(kind)
            ? "balance.private" : "items.offers"), main.gap(16));
        // Under whose it is: no words of the maker's, however long, push that off the page.
        if (!site(item).isEmpty()) {
            LinearLayout picture = new LinearLayout(main);
            picture.setOrientation(LinearLayout.VERTICAL);
            main.page.addView(picture, main.gap(16));
            picture(picture, item);
        }
        main.error = main.text("", 14, main.warn());
        main.page.addView(main.error, main.gap(8));
        if (item.optBoolean("waits") || !known(item)) {
            return;
        }
        boolean token = item.optJSONObject("token") != null, sold = !item.isNull("price");
        String marks = item.optString("marks");
        switch (kind) {
            case "private":
                if (sold) {
                    main.page.addView(main.act("items.copy", v -> hand((TextView) v, item)), main.gap(8));
                    main.page.addView(main.plain("items.back", v -> review(item, "items.back", "sale-cancel",
                        new String[0][], () -> one(kind, item), "place", item.optLong("place"))), main.gap(8));
                    return;
                }
                main.page.addView(main.act("items.give", v -> give(item, token, "")), main.gap(8));
                main.page.addView(main.plain("items.sell", v -> sell(item, true, token)), main.gap(8));
                main.page.addView(main.plain("items.public", v -> home("public", to -> unshield(item, token, to))),
                    main.gap(8));
                return;
            case "items":
                main.page.addView(main.act("items.give", v -> hold(item)), main.gap(8));
                main.page.addView(main.plain("items.sell", v -> sell(item, false, token)), main.gap(8));
                // What its issuer can freeze, or keeps public, is never in a note.
                if (marks.isEmpty()) {
                    main.page.addView(main.plain("items.private", v -> review(item, "items.private", "item-shield",
                        new String[0][], () -> one(kind, item), "item", item.optString("item"))), main.gap(8));
                }
                return;
            default:
                main.page.addView(main.act("items.copy", v -> copied((TextView) v, item.optString("offer"))),
                    main.gap(8));
                main.page.addView(main.plain("items.back", v -> review(item, "items.back", "offer-cancel",
                    new String[0][], () -> one(kind, item), "item", item.optString("item"))), main.gap(8));
        }
    }

    /** What the wallet knows of `item`, in a card: the wallet's own rows, no word of the maker's but a token's name. */
    private LinearLayout what(JSONObject item, String held) {
        LinearLayout card = main.card();
        main.line(card, "items.what", name(item));
        if (known(item)) {
            main.line(card, "items.issuer", item.optString("issuer"));
        }
        if (!item.optString("marks").isEmpty()) {
            main.line(card, "items.marks", item.optString("marks"));
        }
        if (held != null) {
            main.line(card, "activity.detail.into", main.word(held));
        }
        // Not in a review: what goes along is little, and its owner keeps the rest.
        long beside = held == null ? 0 : item.optLong("coins");
        if (beside > 0) {
            main.line(card, "items.beside", Main.coins(beside) + " " + main.word("unit.nlz"));
        }
        if (!item.isNull("price")) {
            main.line(card, "items.price", Main.coins(item.optLong("price")) + " " + main.word("unit.nlz"));
        }
        return card;
    }

    /** One of this wallet's own addresses, the last given out, for `then`. */
    private void home(String kind, java.util.function.Consumer<String> then) {
        main.wallet.ask("addresses", (ok, code, message) -> {
            JSONArray all = ok == null ? null : ok.optJSONArray(kind);
            JSONObject own = all == null ? null : all.optJSONObject((int) ok.optLong("given"));
            if (own == null) {
                main.wrong(ok == null ? main.why(code, message) : main.word("phone.unread"));
            } else {
                then.accept(own.optString("whole"));
            }
        });
    }

    // What is done with one, each a form and its review.

    /** A private one to a private address: whole, or of a token a part and a memo. */
    private void give(JSONObject item, boolean token, String to) {
        form(item, "items.give");
        EditText payee = main.field(main.page, "send.to", false);
        payee.setText(to);
        EditText much = token ? amount("send.amount", item.optString("much")) : null;
        EditText memo = token ? main.field(main.page, "send.memo", false) : null;
        review("items.give", () -> {
            String address = payee.getText().toString().trim();
            if (address.isEmpty() || Payee.open(address) || token && much.length() == 0) {
                return main.word(Payee.open(address) ? "items.give.private" : "send.review.fix");
            }
            List<Object> asked = new ArrayList<>(Arrays.asList("place", item.optLong("place"), "to", address));
            List<String[]> rows = new ArrayList<>();
            rows.add(new String[] {"send.to", Main.cut(address)});
            if (token) {
                asked.addAll(Arrays.asList("much", much.getText().toString().trim()));
                rows.add(new String[] {"send.amount", much.getText().toString().trim()});
                if (memo.length() > 0) {
                    asked.addAll(Arrays.asList("memo", memo.getText().toString()));
                    rows.add(new String[] {"send.memo", memo.getText().toString()});
                }
            }
            review(item, "items.give", "item-pay", rows.toArray(new String[0][]), () -> give(item, token, address),
                asked.toArray());
            return null;
        });
    }

    /** A private one to a public address, this wallet's own unless another is typed. */
    private void unshield(JSONObject item, boolean token, String to) {
        form(item, "items.public");
        EditText payee = main.field(main.page, "send.to", false);
        payee.setText(to);
        EditText much = token ? amount("send.amount", item.optString("much")) : null;
        main.page.addView(main.note("items.public.seen"), main.gap(12));
        review("items.public", () -> {
            String address = payee.getText().toString().trim();
            if (!Payee.open(address) || token && much.length() == 0) {
                return main.word(Payee.open(address) ? "send.review.fix" : "items.give.public");
            }
            List<Object> asked = new ArrayList<>(Arrays.asList("place", item.optLong("place"), "to", address));
            List<String[]> rows = new ArrayList<>();
            rows.add(new String[] {"send.to", Main.cut(address)});
            if (token) {
                asked.addAll(Arrays.asList("much", much.getText().toString().trim()));
                rows.add(new String[] {"send.amount", much.getText().toString().trim()});
            }
            review(item, "items.public", "item-unshield", rows.toArray(new String[0][]),
                () -> unshield(item, token, address), asked.toArray());
            return null;
        });
    }

    /** A public one, whole, to a public address. */
    private void hold(JSONObject item) {
        form(item, "items.give");
        EditText payee = main.field(main.page, "send.to", false);
        review("items.give", () -> {
            String address = payee.getText().toString().trim();
            if (!Payee.open(address)) {
                return main.word("items.give.public");
            }
            review(item, "items.give", "item-give", new String[][] {{"send.to", Main.cut(address)}},
                () -> hold(item), "item", item.optString("item"), "to", address);
            return null;
        });
    }

    /** One put up for sale: a private one in private, and of a token a part; a public one whole, in public. */
    private void sell(JSONObject item, boolean closed, boolean token) {
        form(item, "items.sell");
        EditText price = amount("items.price", "");
        price.setHint("0 " + main.word("unit.nlz"));
        EditText much = closed && token ? amount("send.amount", item.optString("much")) : null;
        EditText buyer = closed ? null : main.field(main.page, "items.buyer", false);
        TextView who = main.note(closed ? "items.sell.private" : "items.sell.public");
        main.page.addView(who, main.gap(12));
        if (buyer != null) {
            buyer.addTextChangedListener(new TextWatcher() {
                @Override
                public void beforeTextChanged(CharSequence text, int start, int count, int after) { }

                @Override
                public void onTextChanged(CharSequence text, int start, int before, int count) { }

                @Override
                public void afterTextChanged(Editable typed) {
                    boolean named = !typed.toString().trim().isEmpty();
                    who.setText(main.word(named ? "items.sell.named" : "items.sell.public"));
                }
            });
        }
        review("items.sell", () -> {
            Long units = Main.units(price.getText().toString());
            String to = buyer == null ? "" : buyer.getText().toString().trim();
            if (units == null || units == 0 || much != null && much.length() == 0) {
                return main.word("send.review.fix");
            }
            if (!to.isEmpty() && !Payee.open(to)) {
                return main.word("items.give.public");
            }
            List<Object> asked = new ArrayList<>(closed ? Arrays.<Object>asList("place", item.optLong("place"))
                : Arrays.<Object>asList("item", item.optString("item")));
            asked.addAll(Arrays.asList("price", units));
            List<String[]> rows = new ArrayList<>();
            rows.add(new String[] {"items.price", Main.coins(units) + " " + main.word("unit.nlz")});
            if (much != null) {
                asked.addAll(Arrays.asList("much", much.getText().toString().trim()));
                rows.add(new String[] {"send.amount", much.getText().toString().trim()});
            }
            if (!to.isEmpty()) {
                asked.addAll(Arrays.asList("buyer", to));
                rows.add(new String[] {"items.buyer", Main.cut(to)});
            }
            review(item, "items.sell", closed ? "sale-make" : "offer-make", rows.toArray(new String[0][]),
                () -> sell(item, closed, token), asked.toArray());
            return null;
        });
    }

    /** An offer brought by its seller, private or public: read back before the passphrase is asked. */
    private void buy(String brought) {
        main.open(Main.OFF);
        main.back = this::list;
        main.page.addView(main.title("items.buy"));
        EditText typed = main.field(main.page, "items.offer", false);
        typed.setText(brought);
        main.error = main.text("", 14, main.warn());
        main.page.addView(main.error, main.gap(12));
        main.foot.setVisibility(View.VISIBLE);
        main.foot.addView(main.act("send.review", v -> {
            String offer = typed.getText().toString().trim();
            if (offer.isEmpty()) {
                main.wrong(main.word("items.offer.wrong"));
                return;
            }
            main.wallet.ask("sale-read", (sale, no, said) -> {
                if (sale != null) {
                    bought(sale, "sale-buy", offer);
                    return;
                }
                main.wallet.ask("offer-read", (open, code, message) -> {
                    if (open != null) {
                        bought(open, "offer-buy", offer);
                    } else {
                        main.wrong(main.why(code, message));
                    }
                }, "offer", offer);
            }, "offer", offer);
        }));
    }

    /** The review of what an offer sells. What the wallet cannot name is not bought. */
    private void bought(JSONObject read, String call, String offer) {
        if (!known(read)) {
            main.wrong(main.word("items.offer.unknown"));
            return;
        }
        List<String[]> rows = new ArrayList<>();
        if (!read.isNull("seller")) {
            rows.add(new String[] {"items.seller", Main.cut(read.optString("seller"))});
        }
        review(read, "items.buy", call, rows.toArray(new String[0][]), () -> buy(offer), "offer", offer);
    }

    // The parts of a form and of a review.

    private void form(JSONObject item, String title) {
        main.open(Main.OFF);
        main.back = this::list;
        main.page.addView(main.title(title));
        TextView of = main.text(name(item) + " \u00b7 " + Main.cut(item.optString("issuer")), 14, main.dim());
        main.page.addView(of, main.gap(6));
    }

    private EditText amount(String label, String filled) {
        EditText typed = main.field(main.page, label, false);
        typed.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL);
        typed.setText(filled);
        return typed;
    }

    /** What reads a form: it goes on to its review and gives null, or gives what is wrong. */
    private interface Reads {
        String wrong();
    }

    private void review(String title, Reads form) {
        main.error = main.text("", 14, main.warn());
        main.page.addView(main.error, main.gap(12));
        main.foot.setVisibility(View.VISIBLE);
        main.foot.addView(main.act("send.review", v -> {
            String wrong = form.wrong();
            if (wrong != null) {
                main.wrong(wrong);
            }
        }));
    }

    /**
     * `call` with `fields` read back: what it is about, `rows` of a label and a value each, the fee as the wallet
     * prices it, and the passphrase that sends it. `form` is the way back.
     */
    private void review(JSONObject item, String title, String call, String[][] rows, Runnable form, Object... fields) {
        main.frame(-1);
        main.page.addView(main.title(title), main.gap(8));
        LinearLayout card = what(item, null);
        for (String[] row : rows) {
            main.line(card, row[0], row[1]);
        }
        TextView fee = main.line(card, "send.fee", "\u2026");
        main.page.addView(card, main.gap(16));
        EditText typed = main.field(main.page, "send.passphrase", true);
        main.error = main.text("", 14, main.warn());
        main.page.addView(main.error, main.gap(12));
        TextView go = main.act(title, v -> {
            if (typed.length() == 0) {
                main.wrong(main.word("send.review.fix"));
                return;
            }
            Object[] asked = with(fields, "passphrase", Main.taken(typed));
            main.working();
            main.wallet.ask(call, (ok, code, message) -> main.after(() ->
                main.finished(ok, code, main.why(code, message), form)), asked);
        });
        go.setEnabled(false);
        main.back = form;
        main.buttons(main.plain("first.back", v -> form.run()), go);
        main.wallet.ask("fee", (ok, code, message) -> {
            if (ok == null) {
                main.wrong(main.why(code, message));
                return;
            }
            fee.setText(Main.coins(ok.optLong("fee")) + " " + main.word("unit.nlz"));
            go.setEnabled(true);
        }, with(fields, "for", call));
    }

    static Object[] with(Object[] fields, String name, Object value) {
        Object[] all = Arrays.copyOf(fields, fields.length + 2);
        all[fields.length] = name;
        all[fields.length + 1] = value;
        return all;
    }

    /** The text of a private sale, for the buyer: the wallet has it once a block holds the sale. */
    private void hand(TextView button, JSONObject item) {
        main.wallet.ask("sale-file", (ok, code, message) -> {
            if (ok == null) {
                main.wrong("item".equals(code) ? main.word("items.copy.wait") : main.why(code, message));
                return;
            }
            copied(button, ok.optString("offer"));
            long lacks = ok.optLong("lacks");
            main.wrong(lacks == 0 ? "" : main.said("items.copy.lacks", "n", String.valueOf(lacks)));
        }, "place", item.optLong("place"));
    }

    private void copied(TextView button, String offer) {
        ClipboardManager board = (ClipboardManager) main.getSystemService(Context.CLIPBOARD_SERVICE);
        board.setPrimaryClip(ClipData.newPlainText(main.word("items.offer"), offer));
        button.setText(main.word("receive.copied"));
        button.setGravity(Gravity.CENTER);
    }
}
