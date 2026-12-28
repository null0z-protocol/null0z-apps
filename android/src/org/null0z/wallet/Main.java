package org.null0z.wallet;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.ColorStateList;
import android.graphics.Rect;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.text.Editable;
import android.text.InputType;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * The app: one screen at a time, each drawn by a method below. First run (a new wallet or one restored, the
 * passphrase, the 24 words), the locked wallet, then Home, Send, Receive, Move and Activity behind a bar of five
 * along the bottom. The look is the desktop app's: black, greys, one green for the coin and the button that acts.
 */
public final class Main extends Activity {
    /** The colours of the screen, dark or light as `paint` sets them. */
    private static int BG, PANEL, CARD, EDGE, EDGE2, FIELD, GREEN, HEAD, INK, MUTED, DIM, WARN, ON_GREEN, PILL, HINT;
    /** The colours a balance's card may take, each from the first at its top to the second at its foot. */
    private static final int[][] FACES = {{0xffff6a00, 0xffe5350c}, {0xffffc928, 0xfff09a00}, {0xff23b98a, 0xff0b7556},
        {0xff46a6ff, 0xff1f5fe0}, {0xff9d3bff, 0xff5a14c2}, {0xffff66cc, 0xffe0129a}, {0xffff3b3b, 0xffb00014},
        {0xffe2e6ff, 0xff94a2ea}, {0xffe8c672, 0xff8f6f1f}, {0xff3c3f43, 0xff0c0d0e}, {0xff2c3e57, 0xff141c28}};
    /** Where the person's choices of look are kept: the theme and each card's colour. Nothing of the wallet. */
    private static final String LOOK = "look";
    /** How much of the card behind shows above the one in front, in dp: its name. */
    private static final int PEEK = 38;
    /** The two balances as last shown, private and public, so a card drawn anew does not start empty. */
    private final String[] last = {"\u2013", "\u2013"};
    /** The fewest characters a passphrase has, as on the desktop. */
    private static final int LEAST = 8;
    /** The longest link of a site taken, in characters, as on the desktop. */
    private static final int LONGEST = 8192;
    /** What stands before a request in a link of the kind Android gives to this app alone (AndroidManifest.xml). */
    private static final String OPEN = "https://null0z.org/open#";
    /** The page the app's releases are on. */
    private static final String DOWNLOADS = "https://null0z.org/downloads";
    /** Units in one NLZ. */
    private static final long COIN = 100_000_000L;
    /** How long the app may be out of sight, in milliseconds, before it locks the wallet when it is back. */
    private static final long AWAY = 60_000;
    /** How long, in milliseconds, a wallet behind the site's node has to catch up with it: a request lasts 2 minutes. */
    private static final long CATCH = 45_000;
    /** The refusals that come before a payment leaves the phone. */
    private static final List<String> BEFORE =
        Arrays.asList("passphrase", "unread", "funds", "moving", "address", "amount", "memo", "processor", "outdated",
            "people", "item", "offer", "gone", "place");
    /** The bar's five, in order: the word and the icon of each. */
    private static final String[] TABS = {"nav.home", "nav.send", "nav.receive", "nav.move", "nav.activity"};
    /** The wallet's own public addresses: what is paid to one from the private balance is a move, to another a payment. */
    private List<String> own = new ArrayList<>();
    /** Whether the public balance's card is the one in front on Home. */
    private boolean facing;
    /** Whether Send pays from the public balance, as the person chose there; null while they have not. */
    private Boolean chosen;
    /** The place in the bar of a screen that is none of the five. */
    static final int OFF = TABS.length;
    private static final int[] ICONS =
        {R.drawable.ic_home, R.drawable.ic_up, R.drawable.ic_down, R.drawable.ic_swap, R.drawable.ic_list};

    private final Map<String, String> words = new HashMap<>();
    Wallet wallet;
    /** The screen's parts: what scrolls, and what stays at the bottom (the buttons of a first-run page). */
    LinearLayout page, foot;
    /** The bar of five, shown while the wallet is open and the keyboard is not. */
    private View bar;
    TextView error;
    /** The state the wallet last said: `up_to_date`, `catching_up`, `behind`, `unreachable`, `too_old` or `outdated`; and its block. */
    private String state = "catching_up";
    private long block = -1;
    /** Whether the network runs newer rules than this app: it needs an update. */
    private boolean old;
    /** The pictures of the NFTs looked at since the wallet was opened, by what each NFT says. */
    final Map<String, Picture> pictures = new LinkedHashMap<String, Picture>() {
        @Override
        protected boolean removeEldestEntry(Map.Entry<String, Picture> eldest) {
            return size() > Picture.KEPT;
        }
    };
    /** Which screen reads the wallet again when the chain moves; null when none does. */
    Runnable again;
    /** Where the phone's Back goes from the screen that shows; null where it leaves the app. */
    Runnable back;
    /** Under a payment being made: which of its transactions is being proven, once there is more than one. */
    private TextView part;
    /** The transactions of the payment being made proven so far. */
    private int parts;

    @Override
    public void onBackPressed() {
        if (back == null) {
            super.onBackPressed();
        } else {
            back.run();
        }
    }

    /** Where the sealed words and the store lie: the folder Android leaves out of backups and transfers. */
    private File folder;
    /** When the app went out of sight, by the clock that runs while the phone sleeps; 0 while it shows. */
    private long left;
    /** The 2,048 words a wallet's 24 are drawn from, read when one is first typed. */
    private String[] list;
    /** True while a new wallet's 24 words show: nothing takes that screen away but the person. */
    private boolean writing;
    /** The 24 words of a wallet being restored, while its passphrase is asked; null otherwise. */
    private char[] restoring;
    /** A site's link that opened the app, until the app shows; and the link whose request is on screen, or null. */
    private String link, asking;
    /** True while the lock shows: what a payment under way comes to waits behind it, in `held`, until it opens. */
    private boolean shut;
    private Runnable held;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        // Nothing of the wallet in screenshots or the list of recent apps. A build made to look at the design
        // (`SHOTS`) lets its screens be pictured; no other build does.
        if (!Built.SHOTS) {
            getWindow().setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE);
        }
        // No other app's window is drawn over this one, so none can hide a payee or an amount under a button.
        if (Build.VERSION.SDK_INT >= 31) {
            getWindow().setHideOverlayWindows(true);
        }
        // Nothing typed here is offered to a password manager to keep.
        getWindow().getDecorView().setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        read("words.txt");
        read("phone.txt");
        paint();
        // Since Android 13 the system's Back goes to a callback, not to onBackPressed.
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, () -> {
                    if (back == null) {
                        moveTaskToBack(true);
                    } else {
                        back.run();
                    }
                });
        }
        folder = getNoBackupFilesDir();
        // The wallet program proves with the processor's AES and carry-less multiplication; on one without them
        // it would end at the first payment, so it is not started.
        if (!fast()) {
            centred("app.title", "phone.processor");
            return;
        }
        locked();
        // Opened again from the list of recent apps, it would bring a request already answered.
        if (saved == null && (getIntent().getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0) {
            link = came(getIntent());
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        link = came(intent);
    }

    /** The request `intent` brings, if any. By way of null0z.org it stands after the `#`, which no server is sent; the
     *  page's address alone opens the wallet and asks nothing. */
    private static String came(Intent intent) {
        String link = intent.getDataString();
        if (link == null || !link.startsWith("https:")) {
            return link;
        }
        return link.startsWith(OPEN) ? "nlz:" + link.substring(OPEN.length()) : null;
    }

    /** A site's link is read once the app shows, when a wallet left for long has been locked. */
    @Override
    protected void onResume() {
        super.onResume();
        String came = link;
        link = null;
        if (came != null && fast()) {
            linked(came, true);
        }
    }

    @Override
    protected void onStop() {
        super.onStop();
        left = SystemClock.elapsedRealtime();
    }

    /** Back in sight after `AWAY` or more, the wallet is locked: its own idle clock stands still while a phone sleeps. */
    @Override
    protected void onStart() {
        super.onStart();
        boolean away = left != 0 && SystemClock.elapsedRealtime() - left >= AWAY;
        left = 0;
        if (away && !writing && fast()) {
            if (wallet != null) {
                wallet.ask("lock", (ok, code, message) -> { });
            }
            // Words or a passphrase typed for a wallet not open yet are not left for whoever picks the phone up.
            if (restoring != null) {
                Arrays.fill(restoring, '\0');
                restoring = null;
            }
            locked();
        }
    }

    @Override
    protected void onDestroy() {
        if (wallet != null) {
            wallet.end();
        }
        super.onDestroy();
    }

    // First run and the lock.

    private void setup() {
        first("first.wallet.title", null, 1);
        // Another wallet may open next: the balances last shown, and what a payment of this one came to, are not
        // its own.
        last[0] = last[1] = "\u2013";
        held = null;
        page.addView(welcome(), 0);
        page.addView(choice("first.wallet.new", null, v -> passphrase(null)), gap(8));
        page.addView(choice("first.wallet.restore", null, v -> restore()), gap(12));
        // Each wallet set aside opens again with its passphrase, the one set aside last first.
        File[] aside = folder.listFiles((dir, name) -> name.startsWith("aside-"));
        Arrays.sort(aside == null ? aside = new File[0] : aside, java.util.Collections.reverseOrder());
        for (File one : aside) {
            // The folder's name carries when it was set aside.
            long at;
            try {
                at = Long.parseLong(one.getName().substring(6));
            } catch (NumberFormatException other) {
                continue;
            }
            String when = android.text.format.DateFormat.getMediumDateFormat(this).format(at) + ", "
                + android.text.format.DateFormat.getTimeFormat(this).format(at);
            page.addView(choice("phone.other.back", when, v -> {
                if (wallet != null) {
                    wallet.end();
                    wallet = null;
                }
                // Two wallets' files never lie in one folder: what is here is set aside first.
                File[] here = folder.listFiles(File::isFile);
                boolean clear = here == null || here.length == 0
                    || moved(folder, new File(folder, "aside-" + System.currentTimeMillis()));
                if (clear && moved(one, folder)) {
                    locked();
                } else {
                    wrong(word("phone.other.failed"));
                }
            }), gap(12));
        }
    }

    /** A step's picture: its icon, large, on a tile of `colour`. */
    private View badge(int drawn, int colour) {
        ImageView sign = icon(drawn, 0xffffffff);
        sign.setPadding(dp(16), dp(16), dp(16), dp(16));
        GradientDrawable under = new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
            new int[] {colour, shade(colour)});
        under.setCornerRadius(dp(20));
        sign.setBackground(under);
        sign.setElevation(dp(6));
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(dp(68), dp(68));
        size.topMargin = dp(18);
        sign.setLayoutParams(size);
        return sign;
    }

    /** The first screen's picture: hex digits falling, as on the site, behind two cards fanned out. */
    private View welcome() {
        FrameLayout picture = new FrameLayout(this);
        picture.addView(new Rain(this, GREEN, dp(17)), new FrameLayout.LayoutParams(-1, -1));
        int wide = dp(190), high = wide * 5 / 8;
        float[][] lie = {{-10, -26, 0}, {7, 26, 14}};
        for (int which = 1; which >= 0; which--) {
            View card = new View(this);
            card.setBackground(new Face(FACES[which == 0 ? 2 : 3], Face.LARGE, dp(14),
                getDrawable(R.drawable.ic_mark).mutate()));
            card.setElevation(dp(which == 0 ? 10 : 6));
            card.setRotation(lie[which][0]);
            card.setTranslationX(dp((int) lie[which][1]));
            card.setTranslationY(dp((int) lie[which][2]));
            picture.addView(card, new FrameLayout.LayoutParams(wide, high, Gravity.CENTER));
        }
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(-1, dp(230));
        size.leftMargin = -page.getPaddingLeft();
        size.rightMargin = -page.getPaddingRight();
        size.bottomMargin = dp(8);
        picture.setLayoutParams(size);
        return picture;
    }

    /** The 24 words of a wallet to restore, a box each: a space or the keyboard's Next goes on to the next box. */
    private void restore() {
        first("first.restore.title", "first.restore.lead", 1);
        page.addView(badge(R.drawable.ic_down, 0xff3d7bff), 1);
        EditText[] cells = new EditText[24];
        LinearLayout offered = new LinearLayout(this);
        offered.setMinimumHeight(dp(44));
        offered.setPadding(0, 0, 0, dp(8));
        for (int row = 0; row < 8; row++) {
            LinearLayout line = new LinearLayout(this);
            for (int column = 0; column < 3; column++) {
                int at = row * 3 + column;
                cells[at] = cell(line, at + 1, column);
            }
            page.addView(line, gap(row == 0 ? 8 : 6));
        }
        for (int at = 0; at < 24; at++) {
            int here = at;
            cells[at].setImeOptions(cells[at].getImeOptions()
                | (at < 23 ? EditorInfo.IME_ACTION_NEXT : EditorInfo.IME_ACTION_DONE));
            cells[at].addTextChangedListener(new TextWatcher() {
                @Override
                public void beforeTextChanged(CharSequence text, int start, int count, int after) { }

                @Override
                public void onTextChanged(CharSequence text, int start, int before, int count) { }

                /** A space ends the word; words pasted together are dealt out over the boxes that follow. */
                @Override
                public void afterTextChanged(Editable typed) {
                    int space = -1;
                    for (int c = 0; c < typed.length() && space < 0; c++) {
                        space = Character.isWhitespace(typed.charAt(c)) ? c : -1;
                    }
                    if (space < 0) {
                        offer(offered, typed, cells, here);
                        return;
                    }
                    int rest = space;
                    while (rest < typed.length() && Character.isWhitespace(typed.charAt(rest))) {
                        rest++;
                    }
                    CharSequence after = typed.subSequence(rest, typed.length());
                    typed.delete(space, typed.length());
                    if (here < 23 && typed.length() > 0) {
                        cells[here + 1].requestFocus();
                        if (after.length() > 0) {
                            cells[here + 1].setText(after);
                            cells[here + 1].setSelection(cells[here + 1].length());
                        }
                    }
                }
            });
        }
        cells[0].requestFocus();
        foot.addView(offered);
        buttons(plain("first.back", v -> {
            for (EditText cell : cells) {
                cell.getText().clear();
            }
            setup();
        }), act("first.continue", v -> {
            int filled = 0, size = 0;
            for (EditText cell : cells) {
                filled += cell.length() > 0 ? 1 : 0;
                size += cell.length() + 1;
            }
            if (filled < 24) {
                wrong(said("first.restore.count", "n", String.valueOf(filled)));
                return;
            }
            // The words joined by spaces in one array, each box cleared as it is read.
            char[] all = new char[size - 1];
            int at = 0;
            for (EditText cell : cells) {
                if (at > 0) {
                    all[at++] = ' ';
                }
                cell.getText().getChars(0, cell.length(), all, at);
                at += cell.length();
                cell.getText().clear();
            }
            passphrase(all);
        }));
    }

    /**
     * Offers in `offered` the list's words that begin as `typed` does, three at most; a tap takes one into box
     * `here` and goes on to the next. What begins no word of the list is drawn in red. The words typed are read
     * where they lie: only the list's own, which are no secret, are made into text.
     */
    private void offer(LinearLayout offered, Editable typed, EditText[] cells, int here) {
        offered.removeAllViews();
        if (list == null) {
            list = lines("bip39.txt").trim().split("\n");
        }
        int found = 0;
        boolean whole = false;
        for (String known : list) {
            if (typed.length() == 0 || known.length() < typed.length() || found == 3 && whole) {
                continue;
            }
            boolean begins = true;
            for (int at = 0; at < typed.length() && begins; at++) {
                begins = known.charAt(at) == Character.toLowerCase(typed.charAt(at));
            }
            if (!begins) {
                continue;
            }
            whole |= known.length() == typed.length();
            if (found++ < 3 && known.length() > typed.length()) {
                TextView chip = plain(known, v -> {
                    cells[here].setText(known);
                    if (here < 23) {
                        cells[here + 1].requestFocus();
                    }
                    offered.removeAllViews();
                });
                chip.setText(known);
                sensitive(chip);
                chip.setTypeface(Typeface.MONOSPACE);
                chip.setPadding(dp(14), dp(8), dp(14), dp(8));
                LinearLayout.LayoutParams beside = new LinearLayout.LayoutParams(-2, -2);
                beside.rightMargin = dp(8);
                offered.addView(chip, beside);
            }
        }
        cells[here].setTextColor(found == 0 && typed.length() > 0 ? WARN : INK);
    }

    /** The passphrase, typed twice: for a new wallet, or with `restored`, the 24 words of one to restore. */
    private void passphrase(char[] restored) {
        first("first.pass.title", null, 2);
        page.addView(badge(R.drawable.ic_key, 0xffff8a1f), 1);
        EditText one = field(page, "first.pass.one", true), two = field(page, "first.pass.two", true);
        restoring = restored;
        buttons(plain("first.back", v -> {
            if (restored != null) {
                Arrays.fill(restored, '\0');
            }
            restoring = null;
            setup();
        }), act("first.pass.go", v -> {
            if (kept(one.getText()) < LEAST) {
                wrong(said("first.pass.short", "least", String.valueOf(LEAST)));
            } else if (!ascii(one.getText())) {
                wrong(word("first.pass.keyboard"));
            } else if (!same(one.getText(), two.getText())) {
                wrong(word("first.pass.differ"));
            } else if (begin()) {
                two.getText().clear();
                v.setEnabled(false);
                if (restored == null) {
                    try {
                        unwritten().createNewFile();
                    } catch (java.io.IOException failed) {
                        v.setEnabled(true);
                        wrong(failed.getMessage());
                        return;
                    }
                    wallet.ask("new", (ok, code, message) -> {
                        // Taken away before it answered, it is not shown.
                        if (wallet == null) {
                            return;
                        }
                        if (ok == null) {
                            unwritten().delete();
                            v.setEnabled(true);
                            wrong(message);
                        } else {
                            written(ok.optString("words"));
                        }
                    }, "passphrase", taken(one));
                } else {
                    restoring = null;
                    wallet.ask("restore", (ok, code, message) -> {
                        if (ok == null) {
                            wallet.end();
                            wallet = null;
                            setup();
                            wrong("words".equals(code) ? word("first.restore.no_wallet") : message);
                        } else {
                            home();
                        }
                    }, "words", restored, "passphrase", taken(one));
                }
            }
        }));
    }

    /** The new wallet's 24 words, shown once: three columns, so they and the button fit one screen. */
    private void written(String shown) {
        first("first.words.title", "first.words.lead", 2);
        page.addView(badge(R.drawable.ic_shield, 0xff23b98a), 1);
        writing = true;
        String[] all = shown.trim().split("\\s+");
        for (int row = 0; row < all.length; row += 3) {
            LinearLayout line = new LinearLayout(this);
            for (int at = row; at < row + 3; at++) {
                LinearLayout cell = new LinearLayout(this);
                cell.setGravity(Gravity.CENTER_VERTICAL);
                cell.setBackground(box(CARD, EDGE, 10));
                cell.setPadding(dp(10), dp(9), dp(8), dp(9));
                TextView number = mono(String.valueOf(at + 1), 11, DIM);
                number.setMinWidth(dp(18));
                cell.addView(number);
                TextView said = mono(at < all.length ? all[at] : "", 14, INK);
                said.setSingleLine();
                sensitive(said);
                cell.addView(said);
                LinearLayout.LayoutParams third = new LinearLayout.LayoutParams(0, -2, 1);
                third.leftMargin = at == row ? 0 : dp(6);
                line.addView(cell, third);
            }
            page.addView(line, gap(row == 0 ? 8 : 6));
        }
        page.addView(note("first.words.warning"), gap(16));
        CheckBox done = new CheckBox(this);
        done.setText(word("first.words.done"));
        done.setTextColor(INK);
        done.setTextSize(15);
        done.setButtonTintList(ColorStateList.valueOf(GREEN));
        done.setPadding(dp(6), dp(10), 0, dp(10));
        foot.addView(done);
        TextView go = act("first.continue", v -> {
            unwritten().delete();
            writing = false;
            if (wallet == null) {
                locked();
            } else {
                home();
            }
        });
        go.setEnabled(false);
        done.setOnCheckedChangeListener((box, ticked) -> go.setEnabled(ticked));
        foot.addView(go, gap(4));
    }

    /** The lock, or the first run if there is no wallet to open. */
    private void locked() {
        unshown();
        pictures.clear();
        if (!new File(folder, "words").exists()) {
            setup();
            return;
        }
        centred("locked.title", null);
        shut = true;
        // Another wallet may open next: the balances last shown are not its own.
        last[0] = last[1] = "\u2013";
        EditText typed = field(page, "first.pass.one", true);
        error = text("", 14, WARN);
        page.addView(error, gap(8));
        page.addView(act("locked.open", v -> {
            if (typed.length() > 0 && begin()) {
                v.setEnabled(false);
                wallet.ask("unlock", (ok, code, message) -> {
                    if (ok == null) {
                        v.setEnabled(true);
                        wrong("passphrase".equals(code) ? word("locked.wrong") : message);
                    } else {
                        // What a payment came to while the lock showed is shown now, else Home.
                        Runnable outcome = held;
                        held = null;
                        shut = false;
                        if (outcome == null) {
                            home();
                        } else {
                            outcome.run();
                        }
                    }
                }, "passphrase", taken(typed));
            }
        }), gap(12));
        page.addView(plain("phone.scan", v -> scan()), gap(8));
    }

    // What a site asks (the coin's docs/running.md).

    /** The camera, for the code a site shows on another screen. */
    private void scan() {
        if (checkSelfPermission(android.Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {android.Manifest.permission.CAMERA}, 0);
            return;
        }
        frame(-1);
        back = this::beneath;
        page.addView(title("phone.scan"), gap(8));
        page.addView(text(word("phone.scan.lead"), 15, MUTED), gap(8));
        FrameLayout seen = new FrameLayout(this);
        seen.setBackground(box(CARD, EDGE, 20));
        seen.setClipToOutline(true);
        int wide = getResources().getDisplayMetrics().widthPixels - dp(40);
        seen.addView(new Scan(this, read -> linked(read, false), () -> wrong(word("phone.scan.none"))));
        LinearLayout.LayoutParams tall = gap(20);
        tall.height = wide * 6 / 5;
        page.addView(seen, tall);
        page.addView(error, gap(12));
        foot.addView(plain("first.back", v -> beneath()));
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] asked, int[] given) {
        if (given.length > 0 && given[0] == PackageManager.PERMISSION_GRANTED) {
            scan();
        } else if (given.length > 0) {
            Toast.makeText(this, word("phone.scan.denied"), Toast.LENGTH_LONG).show();
        }
    }

    /** The screen a site's request came over: the lock, or Home. */
    private void beneath() {
        if (shut) {
            locked();
        } else {
            home();
        }
    }

    /**
     * A site's link, from an app on this phone if `here`, else scanned: the wallet, open or locked, says what it
     * asks. One request shows at a time, so no page can put another's in its place while the person types.
     */
    private void linked(String link, boolean here) {
        if (asking != null) {
            return;
        }
        boolean login = link.startsWith("nlz:login?");
        String not = null;
        if (!login && !link.startsWith("nlz:action?") || link.length() > LONGEST) {
            not = here ? "site.link" : "phone.scan.other";
        } else if (!new File(folder, "words").exists() || unwritten().exists()) {
            not = "site.none";
        } else if (part != null) {
            not = "phone.site.paying";
        }
        if (not != null) {
            Toast.makeText(this, word(not), Toast.LENGTH_LONG).show();
            if (!here) {
                beneath();
            }
            return;
        }
        centred(login ? "site.login" : "site.action", "site.reading");
        back = () -> leave(here);
        page.addView(error, gap(8));
        if (!begin()) {
            return;
        }
        asking = link;
        asks(link, login, here, null, 0);
    }

    /**
     * Has the wallet say what `link` asks. Where a transaction goes with it the site's `draft` of that is fetched, and
     * the wallet compares it before anything is shown: again every two seconds `until` a wallet behind the site's node
     * had time to read its blocks, as one is after a while in the background. What comes back for a request no longer
     * on screen is passed over.
     */
    private void asks(String link, boolean login, boolean here, String draft, long until) {
        wallet.ask(login ? "login-ask" : "action-ask", (ok, code, message) -> {
            if (!link.equals(asking)) {
                return;
            }
            if (ok == null && "behind".equals(code) && SystemClock.elapsedRealtime() < until) {
                page.postDelayed(() -> {
                    if (link.equals(asking)) {
                        asks(link, login, here, draft, until);
                    }
                }, 2000);
            } else if (ok == null) {
                answered(login, "", refused(code, message), WARN, here, null);
            } else if (draft != null || !ok.has("draft")) {
                asked(link, login, here, ok, draft);
            } else {
                new Thread(() -> {
                    Site drafted = Site.ask(ok.optString("draft"), null, true);
                    runOnUiThread(() -> {
                        if (link.equals(asking) && drafted.status == 200) {
                            asks(link, login, here, drafted.text, SystemClock.elapsedRealtime() + CATCH);
                        } else if (link.equals(asking)) {
                            answered(login, "", word("site.silent"), WARN, here, null);
                        }
                    });
                }).start();
            }
        }, with(draft, "link", link));
    }

    /** The fields of a call about an action: with the site's `draft`, if one goes with it. */
    private static Object[] with(String draft, Object... fields) {
        if (draft == null) {
            return fields;
        }
        Object[] all = Arrays.copyOf(fields, fields.length + 2);
        all[fields.length] = "draft";
        all[fields.length + 1] = draft;
        return all;
    }

    /** The request `ok` tells, and the passphrase that answers it. */
    private void asked(String link, boolean login, boolean here, JSONObject ok, String draft) {
        frame(-1);
        asking = link;
        back = () -> leave(here);
        String site = ok.optString("site").replaceFirst("^https://", "");
        page.addView(text(word(login ? "site.login" : "site.action"), 15, MUTED), gap(8));
        TextView name = text(site, 28, HEAD);
        name.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        page.addView(name, gap(4));
        page.addView(cap(login ? "site.says" : "site.asks"), gap(20));
        JSONArray says = ok.optJSONArray("says");
        for (int at = 0; at < (says == null ? 1 : says.length()); at++) {
            page.addView(text(says == null ? ok.optString("text") : says.optString(at), 15, INK), gap(6));
        }
        page.addView(cap("site.address"), gap(20));
        JSONObject address = ok.optJSONObject("address");
        page.addView(address == null ? text(word(shut ? "site.address.either" : "site.address.new"), 15, INK)
            : mono(address.optString("short"), 14, INK), gap(6));
        JSONArray tokens = ok.optJSONArray("tokens");
        for (int at = 0; tokens != null && at < tokens.length(); at++) {
            JSONObject token = tokens.optJSONObject(at), issuer = token.optJSONObject("issuer");
            if (at == 0) {
                page.addView(cap("site.tokens"), gap(20));
            }
            String marks = token.optString("marks");
            page.addView(text(token.optString("name") + (marks.isEmpty() ? "" : ", " + marks), 15, INK), gap(6));
            page.addView(mono(issuer == null ? "" : issuer.optString("short"), 14, MUTED), gap(2));
        }
        TextView yourself = text(word("site.yourself"), 16, HEAD);
        yourself.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        page.addView(yourself, gap(24));
        EditText typed = field(page, "send.passphrase", true);
        page.addView(error, gap(8));
        TextView yes = act("site.yes", null), no = plain("site.no", v -> leave(here));
        yes.setOnClickListener(v -> {
            if (typed.length() == 0) {
                return;
            }
            wrong("");
            yes.setEnabled(false);
            no.setEnabled(false);
            yes.setText(word("site.sending"));
            // Signed and on its way, it is not taken back: how it ends is still said.
            back = () -> { };
            wallet.ask(login ? "login" : "action", (signed, code, message) -> {
                if (!link.equals(asking)) {
                    return;
                }
                if ("passphrase".equals(code)) {
                    yes.setEnabled(true);
                    no.setEnabled(true);
                    yes.setText(word("site.yes"));
                    back = () -> leave(here);
                    wrong(word("send.passphrase.wrong"));
                } else if (signed == null) {
                    answered(login, site, refused(code, message), WARN, here, null);
                } else if (draft != null) {
                    carry(link, site, here, signed, null);
                } else {
                    new Thread(() -> {
                        int status = Site.send(signed.optString("to"), signed.optString("answer"));
                        String done = word("site.done");
                        String marks = signed.optString("marks");
                        runOnUiThread(() -> replied(link, site, here, status == 200 ? done : null, marks, status, null));
                    }).start();
                }
            }, with(draft, "link", link, "passphrase", taken(typed)));
        });
        buttons(no, yes);
    }

    /**
     * Takes an approval that goes with a transaction on: the site is sent the answer in `signed`, unless it brought the
     * `transaction` already, and the wallet sends that, if it is the one approved. What has not left the wallet can be
     * tried again without the passphrase.
     */
    private void carry(String link, String site, boolean here, JSONObject signed, String transaction) {
        if (transaction == null) {
            new Thread(() -> {
                Site reply = Site.ask(signed.optString("to"), signed.optString("answer"), true);
                runOnUiThread(() -> {
                    if (reply.brought() != null) {
                        carry(link, site, here, signed, reply.brought());
                    } else {
                        // The site gives a reply that was lost again.
                        Runnable again = reply.status == 0 ? () -> carry(link, site, here, signed, null) : null;
                        replied(link, site, here, null, "", reply.status, again);
                    }
                });
            }).start();
            return;
        }
        wallet.ask("action-send", (ok, code, message) -> {
            if (ok != null) {
                replied(link, site, here, word("site.action.sent"), signed.optString("marks"), 200, null);
                return;
            }
            // Not once it may have left, nor one that is not what was approved, nor in a wallet locked or stopped.
            boolean left = !Arrays.asList("waits", "draft", "locked", "ended").contains(code);
            String why = !left ? refused(code, message)
                : word(!"relays".equals(code) ? "site.unsent"
                    : message.startsWith("relays: no first relay") ? "failed.busy.lead" : "failed.relays.lead");
            told(link, site, why, here, left ? () -> carry(link, site, here, signed, transaction) : null);
        }, "transaction", transaction);
    }

    /** What the site replied to `link`, `done` if it took the answer. One taken from an app on this phone is told in
     *  passing, and the wallet then goes behind that app. One read from a screen could be answered by whoever saw it,
     *  so the numbers of this wallet's answer are shown for the person to find on the site. */
    private void replied(String link, String site, boolean here, String done, String marks, int status, Runnable again) {
        if (done == null) {
            String why = again != null ? "site.lost" : status == 409 ? "site.answered"
                : status == 403 ? "site.refused" : status == Site.LATER ? "site.later" : "site.silent";
            told(link, site, word(why), here, again);
            return;
        }
        boolean shown = link.equals(asking);
        if (shown && !here) {
            answered(link.startsWith("nlz:login?"), site, done, INK, here, null);
            if (!marks.isEmpty()) {
                for (TextView line : new TextView[] {text(word("phone.site.marks"), 15, MUTED), mono(marks, 24, HEAD)}) {
                    line.setGravity(Gravity.CENTER);
                    page.addView(line, page.getChildCount() - 1, gap(20));
                }
            }
            return;
        }
        Toast.makeText(this, done, Toast.LENGTH_LONG).show();
        if (shown) {
            leave(true);
        }
    }

    /** Leaves a request, approved or refused: the wallet beneath it, and behind the app that asked if that is `here`. */
    private void leave(boolean here) {
        beneath();
        if (here) {
            moveTaskToBack(true);
        }
    }

    /** What went wrong with the answer to `link`: in passing, if its request left the screen meanwhile. */
    private void told(String link, String site, String said, boolean here, Runnable again) {
        if (link.equals(asking)) {
            answered(link.startsWith("nlz:login?"), site, said, WARN, here, again == null ? null : () -> {
                centred("site.action", "site.sending");
                asking = link;
                back = () -> { };
                again.run();
            });
        } else {
            Toast.makeText(this, said, Toast.LENGTH_LONG).show();
        }
    }

    /** How a request ended, and what Try again does, if anything is left to do. */
    private void answered(boolean login, String site, String said, int colour, boolean here, Runnable again) {
        centred(login ? "site.login" : "site.action", null);
        back = () -> leave(here);
        for (TextView line : new TextView[] {text(site, 20, HEAD), text(said, 15, colour)}) {
            line.setGravity(Gravity.CENTER);
            line.setVisibility(line.length() == 0 ? View.GONE : View.VISIBLE);
            page.addView(line, gap(12));
        }
        if (again == null) {
            page.addView(act("site.close", v -> leave(here)), gap(24));
        } else {
            page.addView(act("failed.again", v -> again.run()), gap(24));
            page.addView(plain("site.close", v -> leave(here)), gap(8));
        }
    }

    /** What is said of a request the wallet refused. */
    private String refused(String code, String message) {
        switch (code) {
            case "link": return word("site.link");
            case "transaction": return word("site.transaction");
            case "address": return word("site.address.other");
            // The wallet program's own end has this code too, with nothing beside it.
            case "ended": return word(message.isEmpty() ? "error.ended" : "site.ended");
            case "locked": return word("site.none");
            // The leave for a transaction runs out two minutes after the request.
            case "draft": return message.startsWith("no action waits") ? word("site.ended")
                : said("site.draft", "why", message);
            // The site drafted for a block this wallet has yet to read.
            case "behind": return word("site.behind");
            case "waits": return word("site.waits");
            default: return message;
        }
    }

    // The open wallet's five screens.

    /**
     * Home: the two balances as cards, one stacked behind the other, swapped by a swipe or a tap; then what happened
     * last.
     */
    void home() {
        open(0);
        LinearLayout status = new LinearLayout(this);
        status.setGravity(Gravity.CENTER);
        View dot = new View(this);
        status.addView(dot, new LinearLayout.LayoutParams(dp(8), dp(8)));
        TextView chain = text("", 13, MUTED);
        chain.setPadding(dp(8), 0, 0, 0);
        status.addView(chain);
        page.addView(status, gap(4));
        TextView update = plain("update.needed", v -> {
            try {
                startActivity(new android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(DOWNLOADS)));
            } catch (android.content.ActivityNotFoundException none) {
                ((TextView) v).setText("null0z.org/downloads");
            }
        });
        page.addView(update, gap(12));
        TextView held = text(last[0], 40, HEAD), shown = text(last[1], 40, HEAD);
        View[] cards = {balance(0, held, v -> cardEdit(0, this::home)), balance(1, shown, v -> cardEdit(1, this::home))};
        page.addView(deck(cards, which -> cardEdit(which, this::home)), gap(28));
        TextView more = text("", 13, MUTED);
        more.setGravity(Gravity.CENTER);
        more.setVisibility(View.GONE);
        page.addView(more, gap(10));
        LinearLayout group = group("items.group");
        row(group, R.drawable.ic_card, 0xff7c5cff, "items.title", null, v -> new Items(this).list());
        row(group, R.drawable.ic_lock, 0xff2f8f7a, "rules.title", null, v -> new Rules(this).list());
        LinearLayout above = new LinearLayout(this);
        above.setGravity(Gravity.CENTER_VERTICAL);
        above.addView(heading("home.recent"), new LinearLayout.LayoutParams(0, -2, 1));
        TextView all = text(word("home.all"), 14, GREEN);
        all.setPadding(dp(12), dp(12), 0, dp(12));
        all.setOnClickListener(v -> activity());
        above.addView(all);
        page.addView(above, gap(24));
        LinearLayout recent = new LinearLayout(this);
        recent.setOrientation(LinearLayout.VERTICAL);
        page.addView(recent);
        again = () -> {
            update.setVisibility(old ? View.VISIBLE : View.GONE);
            // While an update is needed, nothing is called up to date beside it.
            boolean read = "up_to_date".equals(state), stopped = "unreachable".equals(state) || "too_old".equals(state)
                || "outdated".equals(state);
            dot.setBackground(box(read && !old ? GREEN : stopped ? WARN : DIM, 0, 99));
            chain.setText((read && old ? "" : word("state." + state) + "  \u00b7  ")
                + (block < 0 ? "" : word("state.block") + " " + block + "  \u00b7  ") + word("state.network.test"));
            wallet.ask("balance", (ok, code, message) -> {
                if (ok == null) {
                    return;
                }
                last[0] = coins(ok.optLong("private"));
                last[1] = coins(ok.optLong("public"));
                held.setText(last[0]);
                shown.setText(last[1]);
                long older = ok.optLong("moving"), mined = ok.optLong("waiting");
                String lines = "";
                if (mined > 0) {
                    lines = said("home.mining", "amount", coins(mined), "block", String.valueOf(ok.optLong("ripens_at")));
                }
                if (older > 0) {
                    lines += (lines.isEmpty() ? "" : "\n") + said("home.older", "amount", coins(older));
                }
                more.setText(lines);
                more.setVisibility(lines.isEmpty() ? View.GONE : View.VISIBLE);
            });
            wallet.ask("activity", (ok, code, message) -> listed(recent, ok, 4), "count", 8L);
        };
        again.run();
        wallet.ask("addresses", (ok, code, message) -> {
            JSONArray open = ok == null ? null : ok.optJSONArray("public");
            List<String> now = new ArrayList<>();
            for (int at = 0; open != null && at < open.length(); at++) {
                now.add(open.optJSONObject(at).optString("whole"));
            }
            if (!now.isEmpty() && !now.equals(own)) {
                own = now;
                again.run();
            }
        });
    }

    /** Send: who is paid, how much and the memo; Review, pinned at the foot, goes on. */
    private void send() {
        chosen = null;
        send(new ArrayList<>());
    }

    /** Send with `people` put down already: the last of them in the fields, those before it listed above. */
    private void send(List<Payee> people) {
        int before = Math.max(people.size() - 1, 0);
        List<Payee> listed = new ArrayList<>(people.subList(0, before));
        if (people.isEmpty()) {
            send(listed, "", "", "");
        } else {
            Payee last = people.get(before);
            send(listed, last.to, coins(last.units), last.memo);
        }
    }

    private void send(List<Payee> listed, String payee, String sum, String said) {
        open(1);
        foot.setVisibility(View.VISIBLE);
        page.addView(title("nav.send"));
        LinearLayout ways = new LinearLayout(this);
        page.addView(ways, gap(16));
        TextView have = text("", 13, DIM);
        page.addView(have, gap(8));
        // Those listed stand over the fields, each with what takes it off; what is typed under them stays.
        LinearLayout paid = listed.isEmpty() ? null : group("send.people");
        EditText to = field(page, "send.to", false), amount = field(page, "send.amount", false);
        amount.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL);
        EditText memo = field(page, "send.memo", false);
        for (int at = 0; paid != null && at < listed.size(); at++) {
            Payee one = listed.get(at);
            paid.addView(person(at + 1, one, v -> {
                List<Payee> others = new ArrayList<>(listed);
                others.remove(one);
                send(others, to.getText().toString(), amount.getText().toString(), memo.getText().toString());
            }));
        }
        amount.setHint("0 " + word("unit.nlz"));
        to.setText(payee);
        amount.setText(sum);
        memo.setText(said);
        // What each balance has to pay with, the private one first, once the wallet says.
        String[] has = {"", ""};
        Runnable[] from = {null};
        from[0] = () -> {
            boolean openly = openly(listed.isEmpty(), to.getText().toString());
            ways.removeAllViews();
            ways.addView(toggle("balance.private", "balance.public", !openly, v -> {
                chosen = false;
                from[0].run();
            }, v -> {
                chosen = true;
                from[0].run();
            }), new LinearLayout.LayoutParams(-1, -2));
            have.setText(has[openly ? 1 : 0]);
        };
        from[0].run();
        to.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence text, int start, int count, int after) { }

            @Override
            public void onTextChanged(CharSequence text, int start, int before, int count) { }

            @Override
            public void afterTextChanged(Editable text) {
                from[0].run();
            }
        });
        wallet.ask("balance", (ok, code, message) -> {
            if (ok != null) {
                String end = " " + word("unit.nlz") + " " + word("send.available");
                has[0] = coins(ok.optLong("private")) + end;
                has[1] = coins(ok.optLong("public_ready")) + end;
                from[0].run();
            }
        });
        TextView more = plain("send.people.add", v -> {
            List<Payee> all = typed(listed, to, amount, memo);
            if (all != null && all.size() > listed.size()) {
                send(all, "", "", "");
            } else if (all != null) {
                wrong(word("send.review.fix"));
            }
        });
        more.setEnabled(listed.size() + 1 < Payee.MOST);
        page.addView(more, gap(16));
        error = text("", 14, WARN);
        page.addView(error, gap(12));
        foot.addView(act("send.review", v -> {
            List<Payee> all = typed(listed, to, amount, memo);
            if (all != null) {
                review(all);
            }
        }));
    }

    /** Whether Send pays from the public balance: as the person chose there, else with its card in front on Home, but
     *  never a private address, whose payer and amount would stand on the chain. `alone` says no others are listed. */
    private boolean openly(boolean alone, String to) {
        return chosen != null ? chosen : facing && alone && (to.trim().isEmpty() || Payee.open(to));
    }

    /**
     * Those `listed` and the one in the fields, or those listed alone where the fields are empty; `null`, with what is
     * wrong said, if the fields name nobody whole, or a list would hold a public address.
     */
    private List<Payee> typed(List<Payee> listed, EditText to, EditText amount, EditText memo) {
        List<Payee> all = new ArrayList<>(listed);
        String payee = to.getText().toString().trim(), sum = amount.getText().toString();
        if (!listed.isEmpty() && payee.isEmpty() && sum.trim().isEmpty() && memo.length() == 0) {
            return all;
        }
        Long units = units(sum);
        if (units == null || units == 0 || payee.isEmpty()) {
            wrong(word("send.review.fix"));
            return null;
        }
        if (!listed.isEmpty() && Payee.open(payee)) {
            wrong(word("send.people.private"));
            return null;
        }
        all.add(new Payee(payee, units, memo.getText().toString()));
        if (Payee.total(all) < 0) {
            wrong(word("send.review.fix"));
            return null;
        }
        return all;
    }

    /** One of a payment's people as a row: number, address, amount and memo, and with `drop` what takes them off. */
    private View person(int number, Payee one, View.OnClickListener drop) {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(16), dp(12), dp(drop == null ? 16 : 4), dp(12));
        LinearLayout who = new LinearLayout(this);
        who.setOrientation(LinearLayout.VERTICAL);
        who.addView(mono(number + ". " + cut(one.to), 13, INK));
        who.addView(text(coins(one.units) + " " + word("unit.nlz"), 14, MUTED), gap(4));
        if (!one.memo.isEmpty()) {
            who.addView(text(one.memo, 13, DIM), gap(4));
        }
        row.addView(who, new LinearLayout.LayoutParams(0, -2, 1));
        if (drop != null) {
            TextView off = text(word("send.people.drop"), 14, GREEN);
            off.setPadding(dp(12), dp(12), dp(12), dp(12));
            off.setOnClickListener(drop);
            row.addView(off);
        }
        return row;
    }

    /** The payment to `people` read back with its fee, and the passphrase that sends it. */
    private void review(List<Payee> people) {
        frame(-1);
        page.addView(title("send.review"), gap(8));
        long units = Payee.total(people);
        Payee only = people.get(0);
        boolean several = people.size() > 1;
        boolean openly = openly(!several, only.to);
        String from = openly ? "public" : "private";
        // Public coins paid to a public address are signed for alone: nothing is proven, and it is sent at once.
        boolean signed = openly && !several && Payee.open(only.to);
        if (several) {
            LinearLayout paid = group("send.people.paid");
            for (int at = 0; at < people.size(); at++) {
                paid.addView(person(at + 1, people.get(at), null));
            }
        }
        LinearLayout card = card();
        line(card, "send.to", several ? said("send.people.count", "n", String.valueOf(people.size())) : cut(only.to));
        line(card, "send.amount", coins(units) + " " + word("unit.nlz"));
        if (!several && !only.memo.isEmpty()) {
            line(card, "send.memo", only.memo);
        }
        TextView fee = line(card, "send.fee", "\u2026"), total = line(card, "send.total", "\u2026");
        page.addView(card, gap(16));
        EditText typed = field(page, "send.passphrase", true);
        error = text("", 14, WARN);
        page.addView(error, gap(12));
        TextView go = act("send.go", v -> {
            if (typed.length() == 0) {
                wrong(word("send.review.fix"));
                return;
            }
            char[] passphrase = taken(typed);
            if (signed) {
                v.setEnabled(false);
                back = () -> { };
                // Never on the page: it says that a payment is under way.
                part = text("", 14, INK);
                parts = 0;
            } else {
                working();
            }
            Wallet.Heard heard = (ok, code, message) -> after(() -> {
                if (signed && ok != null && !ok.has("left")) {
                    centred("sent.title", null);
                    page.addView(act("nav.home", home -> home()), gap(24));
                    return;
                }
                finished(ok, code, why(code, message),
                    () -> send(ok != null && ok.has("left") ? Payee.unpaid(people, ok.optLong("left")) : people));
            });
            if (several) {
                wallet.ask("send", heard, "passphrase", passphrase, "from", from, "people",
                    people.toArray(new Payee[0]));
            } else {
                wallet.ask("send", heard, "passphrase", passphrase, "from", from, "to", only.to, "amount", units, "memo",
                    only.memo);
            }
        });
        go.setEnabled(false);
        back = () -> send(people);
        buttons(plain("first.back", v -> back.run()), go);
        // The wallet prices the payment; one it would refuse is said here, before any passphrase.
        Wallet.Heard priced = (ok, code, message) -> {
            // Left or locked meanwhile: another screen is up.
            if (!card.isAttachedToWindow()) {
                return;
            }
            if (ok == null) {
                wrong(why(code, message));
                return;
            }
            fee.setText(coins(ok.optLong("fee")) + " " + word("unit.nlz"));
            total.setText(coins(units + ok.optLong("fee")) + " " + word("unit.nlz"));
            // More than one transaction carries it: each pays a fee and takes its time.
            if (ok.optInt("payments", 1) > 1) {
                line(card, "send.parts", String.valueOf(ok.optInt("payments")));
            }
            go.setEnabled(true);
        };
        if (several) {
            wallet.ask("fee", priced, "for", "send", "from", from, "people", people.toArray(new Payee[0]));
        } else {
            wallet.ask("fee", priced, "for", "send", "from", from, "to", only.to, "amount", units);
        }
    }

    private void receive() {
        receive(false);
    }

    /** Receive: the private address or, with `open`, the public one, with Copy. */
    private void receive(boolean open) {
        open(2);
        page.addView(title("nav.receive"));
        page.addView(toggle("receive.private.title", "receive.public.title", !open, v -> receive(false), v -> receive(true)),
            gap(16));
        LinearLayout card = card();
        card.setPadding(dp(14), dp(14), dp(14), dp(16));
        page.addView(card, gap(12));
        wallet.ask("addresses", (ok, code, message) -> {
            JSONArray all = ok == null ? null : ok.optJSONArray(open ? "public" : "private");
            JSONObject first = all == null ? null : all.optJSONObject(0);
            if (first == null) {
                return;
            }
            String whole = first.optString("whole"), brief = first.optString("short");
            Qr drawn = new Qr(this, whole);
            if (drawn.made()) {
                // White to the card's edges, and the screen at its brightest while a camera reads it.
                LinearLayout paper = new LinearLayout(this);
                paper.setBackground(box(0xffffffff, 0, 14));
                paper.setPadding(dp(6), dp(6), dp(6), dp(6));
                paper.addView(drawn, new LinearLayout.LayoutParams(-1, -2));
                card.addView(paper);
                WindowManager.LayoutParams lit = getWindow().getAttributes();
                lit.screenBrightness = 1;
                getWindow().setAttributes(lit);
            }
            card.addView(cap(open ? "receive.public.title" : "receive.private.title"), gap(drawn.made() ? 16 : 0));
            TextView address = mono(open || brief.isEmpty() ? whole : brief, 15, INK);
            address.setLineSpacing(dp(3), 1);
            card.addView(address, gap(10));
            TextView copy = act("receive.copy", null);
            copy.setOnClickListener(v -> {
                ClipboardManager board = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
                board.setPrimaryClip(ClipData.newPlainText(word("nav.receive"), whole));
                copy.setText(word("receive.copied"));
            });
            card.addView(copy, gap(18));
            card.addView(plain("receive.share", v -> startActivity(android.content.Intent.createChooser(
                new android.content.Intent(android.content.Intent.ACTION_SEND).setType("text/plain")
                    .putExtra(android.content.Intent.EXTRA_TEXT, whole), null))), gap(8));
            if (!open && !brief.isEmpty()) {
                TextView full = plain("receive.full", null);
                full.setOnClickListener(v -> {
                    address.setText(whole);
                    address.setTextSize(11);
                    full.setVisibility(View.GONE);
                });
                card.addView(full, gap(8));
            }
        });
    }

    private void move() {
        move(false, "");
    }

    /** Move between the balances: with `shield` from the public one into the private one, else the other way; `sum`
     *  is filled in, as when what a move stopped part way left is moved again. */
    private void move(boolean shield, String sum) {
        open(3);
        page.addView(title("move.title"));
        page.addView(toggle("move.unshield", "move.shield", !shield, v -> move(false, ""), v -> move(true, "")), gap(16));
        foot.setVisibility(View.VISIBLE);
        EditText amount = field(page, "send.amount", false);
        amount.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL);
        amount.setHint("0 " + word("unit.nlz"));
        amount.setText(sum);
        EditText typed = field(page, "send.passphrase", true);
        page.addView(note("move.linked"), gap(12));
        error = text("", 14, WARN);
        page.addView(error, gap(10));
        foot.addView(act("move.go", v -> {
            Long units = units(amount.getText().toString());
            if (units == null || units == 0 || typed.length() == 0) {
                wrong(word("send.review.fix"));
                return;
            }
            char[] passphrase = taken(typed);
            working();
            wallet.ask("move", (ok, code, message) -> after(() -> finished(ok, code,
                why(code, message), () -> move(shield, rest(ok, units)))),
                "passphrase", passphrase, "direction", shield ? "shield" : "unshield", "amount", units);
        }));
    }

    /** Settings: the passphrase, locking, the node read from, and what this app is, as rows in groups. */
    private void settings() {
        open(TABS.length);
        page.addView(title("phone.settings"));
        back = this::home;
        LinearLayout safe = group("phone.settings.security");
        row(safe, R.drawable.ic_key, 0xffff8a1f, "phone.settings.passphrase", null, v -> passphraseChange());
        row(safe, R.drawable.ic_lock, 0xffe5484d, "phone.settings.lock", null, v -> {
            wallet.ask("lock", (ok, code, message) -> { });
            locked();
        });
        row(safe, R.drawable.ic_swap, 0xff7c5cff, "phone.other", null, v -> another());
        LinearLayout look = group("phone.look");
        row(look, R.drawable.ic_palette, 0xffe0129a, light() ? "phone.look.light" : "phone.look.dark", null, null);
        android.widget.Switch dark = new android.widget.Switch(this);
        dark.setChecked(!light());
        dark.setOnCheckedChangeListener((v, on) -> {
            getSharedPreferences(LOOK, MODE_PRIVATE).edit().putString("theme", on ? "dark" : "light").apply();
            paint();
            settings();
        });
        ((LinearLayout) look.getChildAt(0)).addView(dark);
        row(look, R.drawable.ic_card, 0xff23b98a, "phone.look.card0", null, v -> cardEdit(0, this::settings));
        row(look, R.drawable.ic_card, 0xff3d7bff, "phone.look.card1", null, v -> cardEdit(1, this::settings));
        LinearLayout net = group("phone.settings.network");
        String node = lines("peers").trim().split("\\s+")[0];
        row(net, R.drawable.ic_route, 0xff7c5cff, "phone.settings.node", node.split("=")[0], v -> nodeChoice());
        row(net, R.drawable.ic_globe, 0xff2f9bff, "phone.settings.chain", word("state.network.test"), null);
        LinearLayout about = group("phone.settings.about");
        String version = "";
        try {
            version = getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (android.content.pm.PackageManager.NameNotFoundException absent) {
            // This app's own package is always there.
        }
        row(about, R.drawable.ic_info, 0xff6b7280, "phone.settings.version", version, null);
    }

    /** A group of Settings' rows under its name, in one card. */
    private LinearLayout group(String name) {
        page.addView(cap(name), gap(24));
        LinearLayout rows = new LinearLayout(this);
        rows.setOrientation(LinearLayout.VERTICAL);
        rows.setBackground(box(CARD, EDGE, 18));
        page.addView(rows, gap(8));
        return rows;
    }

    /**
     * Another wallet, from Settings, while this one is open: so no one who holds the phone for a minute puts a wallet
     * of their own in its place. This one's files are set aside in a folder of their own, never deleted, and the first
     * run starts again; its passphrase opens it again from there.
     */
    private void another() {
        open(TABS.length);
        back = this::settings;
        page.addView(title("phone.other"));
        page.addView(text(word("phone.other.lead"), 15, MUTED), gap(8));
        error = text("", 14, WARN);
        page.addView(error, gap(8));
        page.addView(act("phone.other", v -> {
            if (wallet != null) {
                wallet.end();
                wallet = null;
            }
            if (!moved(folder, new File(folder, "aside-" + System.currentTimeMillis()))) {
                locked();
                wrong(word("phone.other.failed"));
                return;
            }
            setup();
        }), gap(16));
    }

    /**
     * Moves a wallet's files from `from` to `to`, a folder made or removed with them, `words` last: until it has
     * moved the wallet is where it was, and a move that fails is undone. False if it failed.
     */
    private static boolean moved(File from, File to) {
        File[] all = from.listFiles(File::isFile);
        if (all == null || !to.isDirectory() && !to.mkdir()) {
            return false;
        }
        Arrays.sort(all, (one, two) -> Boolean.compare(one.getName().equals("words"), two.getName().equals("words")));
        for (int at = 0; at < all.length; at++) {
            if (!all[at].renameTo(new File(to, all[at].getName()))) {
                while (--at >= 0) {
                    new File(to, all[at].getName()).renameTo(all[at]);
                }
                to.delete();
                return false;
            }
        }
        from.delete();
        return true;
    }

    /** One row of Settings: an icon on a tile of `tile`, its name, what it is set to, and an arrow where it leads on. */
    private void row(LinearLayout rows, int drawn, int tile, String name, String value,
        View.OnClickListener pressed) {
        if (rows.getChildCount() > 0) {
            View rule = new View(this);
            rule.setBackgroundColor(EDGE);
            LinearLayout.LayoutParams inset = new LinearLayout.LayoutParams(-1, dp(1));
            inset.leftMargin = dp(60);
            rows.addView(rule, inset);
        }
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(14), dp(12), dp(12), dp(12));
        ImageView sign = icon(drawn, 0xffffffff);
        sign.setPadding(dp(6), dp(6), dp(6), dp(6));
        GradientDrawable under = new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
            new int[] {tile, shade(tile)});
        under.setCornerRadius(dp(9));
        sign.setBackground(under);
        row.addView(sign, new LinearLayout.LayoutParams(dp(32), dp(32)));
        TextView named = text(word(name), 15, INK);
        named.setPadding(dp(14), 0, dp(8), 0);
        row.addView(named, new LinearLayout.LayoutParams(0, -2, 1));
        if (value != null) {
            TextView set = text(value, 14, DIM);
            set.setSingleLine();
            set.setEllipsize(TextUtils.TruncateAt.MIDDLE);
            set.setMaxWidth(dp(170));
            row.addView(set);
        }
        if (pressed != null) {
            row.addView(icon(R.drawable.ic_right, DIM), new LinearLayout.LayoutParams(dp(20), dp(20)));
            row.setBackground(pressed(null, 18));
            row.setOnClickListener(pressed);
        }
        rows.addView(row);
    }

    /** Settings, the passphrase: the one in use, then the new one twice. */
    private void passphraseChange() {
        open(TABS.length);
        back = this::settings;
        page.addView(title("phone.settings.passphrase"));
        EditText now = field(page, "phone.settings.passphrase.now", true);
        EditText one = field(page, "phone.settings.passphrase.new", true), two = field(page, "first.pass.two", true);
        error = text("", 14, WARN);
        page.addView(error, gap(12));
        foot.setVisibility(View.VISIBLE);
        foot.addView(act("phone.settings.passphrase.go", v -> {
            if (now.length() == 0) {
                wrong(word("send.review.fix"));
                return;
            }
            if (kept(one.getText()) < LEAST) {
                wrong(said("first.pass.short", "least", String.valueOf(LEAST)));
                return;
            }
            if (!ascii(one.getText())) {
                wrong(word("first.pass.keyboard"));
                return;
            }
            if (!same(one.getText(), two.getText())) {
                wrong(word("first.pass.differ"));
                return;
            }
            char[] old = taken(now), fresh = taken(one);
            two.getText().clear();
            wallet.ask("change-passphrase", (ok, code, message) -> {
                if (ok != null) {
                    settings();
                    Toast.makeText(this, word("phone.settings.passphrase.done"), Toast.LENGTH_SHORT).show();
                } else {
                    wrong(why(code, message));
                }
            }, "passphrase", old, "new", fresh);
        }));
    }

    /** Settings, the node: one typed in to be read from first, or the app's own again. */
    private void nodeChoice() {
        open(TABS.length);
        back = this::settings;
        page.addView(title("phone.settings.node"));
        EditText place = field(page, "phone.settings.node.place", false);
        place.setHint("203.0.113.7:18445");
        error = text("", 14, WARN);
        page.addView(error, gap(12));
        foot.setVisibility(View.VISIBLE);
        buttons(plain("phone.settings.node.default", v -> wallet.ask("use-node", (ok, code, message) -> {
            if (ok != null) {
                settings();
            } else {
                wrong(why(code, message));
            }
        })), act("phone.settings.node.go", v -> {
            String typed = place.getText().toString().trim();
            if (typed.isEmpty()) {
                wrong(word("send.review.fix"));
                return;
            }
            wallet.ask("use-node", (ok, code, message) -> {
                if (ok != null) {
                    settings();
                } else {
                    wrong(why(code, message));
                }
            }, "node", typed);
        }));
    }

    private void activity() {
        open(4);
        page.addView(title("nav.activity"));
        LinearLayout list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        page.addView(list, gap(8));
        again = () -> wallet.ask("activity", (ok, code, message) -> listed(list, ok, 50));
        again.run();
    }

    /** A refusal in the screen's words where it has them, else as the wallet said it. */
    String why(String code, String message) {
        return "passphrase".equals(code) ? word("send.passphrase.wrong")
            : "node".equals(code) && message != null && message.contains("not read yet") ? word("phone.unread")
            : message != null && message.startsWith("too little until your last") ? word("send.error.waiting")
            : "offer".equals(code) && message != null && message.endsWith("another buyer") ? word("items.offer.other")
            : "offer".equals(code) ? word("items.offer.wrong") : "gone".equals(code) ? word("items.offer.gone")
            : "item".equals(code) ? word("items.held")
            : "too little".equals(message) ? word("send.error.funds")
            : message != null && message.startsWith("payee ")
                ? said("send.people.wrong", "n", message.substring(6).split(":")[0]) : message;
    }

    /** What is left to pay of `units` after the answer `ok`: all of it, unless a payment stopped part way. */
    private String rest(JSONObject ok, long units) {
        return coins(ok != null && ok.has("left") ? ok.optLong("left") : units);
    }

    /** A payment being proven and sent: nothing to press, and the bar away, until the wallet answers. */
    void working() {
        centred("send.progress", "send.proving");
        // A payment under way is not left by the phone's Back.
        back = () -> { };
        ProgressBar turning = new ProgressBar(this);
        turning.setIndeterminateTintList(ColorStateList.valueOf(GREEN));
        page.addView(turning, gap(28));
        part = text("", 14, INK);
        part.setGravity(Gravity.CENTER);
        parts = 0;
        page.addView(part, gap(16));
        TextView keep = note("send.keep_open");
        keep.setGravity(Gravity.CENTER);
        page.addView(keep, gap(24));
    }

    /** Shows `outcome` now, or once the wallet is open again if the lock shows: its payee and amount stay behind it. */
    void after(Runnable outcome) {
        part = null;
        if (shut) {
            held = outcome;
        } else {
            outcome.run();
        }
    }

    /** What became of the payment `ok` answers: sent, sent in part, or refused with `why` and a way back to the
     *  form. "Nothing left your wallet" is said only of the refusals that come before a payment leaves; one that may
     *  be mined yet is not offered again, and of any other the person is sent to Activity first. */
    void finished(JSONObject ok, String code, String why, Runnable back) {
        boolean sent = ok != null;
        // Where nothing is left to send, the last part alone may be on its way: the payment waits.
        if (sent && ok.has("left") && ok.optLong("left") > 0) {
            // A payment in several transactions stopped part way: those sent stand, and Activity shows them.
            JSONArray went = ok.optJSONArray("txids");
            // None is sure to have gone where the first part itself may be on its way.
            boolean none = went != null && went.length() == 0;
            TextView lead = text(said(none ? "sent.some.none" : "sent.some.lead",
                "sent", String.valueOf(went == null ? 1 : went.length()), "left", coins(ok.optLong("left"))), 15, MUTED);
            centred(none ? "waits.title" : "sent.some.title", null);
            lead.setGravity(Gravity.CENTER);
            page.addView(lead, gap(12));
            error = text(ok.optString("why"), 14, WARN);
            error.setGravity(Gravity.CENTER);
            page.addView(error, gap(8));
            // A part the wallet cannot say of is not among what is left: it is looked for in Activity, never paid again.
            long waits = ok.optLong("waits");
            if (waits > 0) {
                TextView may = text(said("sent.some.waits", "waits", coins(waits)), 15, MUTED);
                may.setGravity(Gravity.CENTER);
                page.addView(may, gap(12));
                page.addView(act("waits.activity", v -> activity()), gap(24));
            }
            TextView rest = waits > 0 ? plain("sent.some.rest", v -> back.run()) : act("sent.some.rest", v -> back.run());
            page.addView(rest, gap(waits > 0 ? 8 : 24));
            page.addView(plain("nav.home", v -> home()), gap(8));
            return;
        }
        if ("waits".equals(code) || sent && ok.has("left")) {
            centred("waits.title", "waits.lead");
            page.addView(act("waits.activity", v -> activity()), gap(24));
            return;
        }
        boolean relays = "relays".equals(code);
        centred(sent ? "sent.title" : "failed.title", sent ? "sent.lead"
            : relays ? why.startsWith("relays: no first relay") ? "failed.busy.lead" : "failed.relays.lead"
            : BEFORE.contains(code) ? "failed.lead" : "failed.node.lead");
        if (!sent && !relays) {
            error = text(why, 14, WARN);
            error.setGravity(Gravity.CENTER);
            page.addView(error, gap(8));
        }
        page.addView(act(sent ? "nav.home" : relays ? "failed.again" : "failed.change", v -> {
            if (sent) {
                home();
            } else {
                back.run();
            }
        }), gap(24));
    }

    /** The payments in `ok`, at most `most`, as rows of `list`: a ring with an arrow, what and when, the amount. */
    private void listed(LinearLayout list, JSONObject ok, int most) {
        JSONArray items = ok == null ? null : ok.optJSONArray("items");
        if (items == null) {
            // Refused, as while a wallet made again from its words has yet to read the chain: that is not "no payments".
            // What the list shows stays, and the wallet says when to ask again.
            if (list.getChildCount() == 0) {
                list.addView(note("home.reading"), gap(12));
            }
            return;
        }
        list.removeAllViews();
        int shown = 0;
        for (int at = 0; at < items.length() && shown < most; at++) {
            JSONObject item = items.optJSONObject(at);
            String kind = item.optString("kind"), was = item.optString("state");
            if ("dropped".equals(was)) {
                continue;
            }
            // A token's or an NFT's line: `got` came to the balance, `amount` left it.
            boolean thing = "item".equals(kind), mined = "mined".equals(was);
            // A call to a contract, made with another program of the same wallet: what left or came, or a no and its fee.
            boolean call = "call".equals(kind);
            if (call && "refused".equals(item.optString("did"))) {
                kind = "call_refused";
            }
            // A private contract paid into, called, or left with what was paid in.
            boolean ruled = "rule".equals(kind);
            if (ruled) {
                String did = item.optString("did");
                kind = "paid_in".equals(did) ? "rule_paid" : "taken_back".equals(did) ? "rule_back" : "rule_called";
            }
            if ("unshielded".equals(kind) && !own.isEmpty() && !own.contains(item.optString("to"))) {
                // The private balance paid somebody's public address.
                kind = "sent";
            }
            long got = item.optLong("got"), amount = item.optLong("amount");
            boolean came = "received".equals(kind) || "mined".equals(kind)
                || (call || ruled) && got > 0 || thing && (got > 0 || "came".equals(item.optString("did")) && amount == 0);
            // A move within the private balance costs the fee alone, and so does an NFT given away.
            long units = got > 0 ? got : amount == 0 || "moved".equals(kind) ? item.optLong("fee") : amount;
            LinearLayout row = new LinearLayout(this);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(0, dp(14), 0, dp(14));
            ImageView arrow = icon(came ? R.drawable.ic_down : R.drawable.ic_up, came ? GREEN : INK);
            arrow.setBackground(box(CARD, EDGE, 99));
            arrow.setPadding(dp(10), dp(10), dp(10), dp(10));
            row.addView(arrow, new LinearLayout.LayoutParams(dp(40), dp(40)));
            LinearLayout what = new LinearLayout(this);
            what.setOrientation(LinearLayout.VERTICAL);
            what.setPadding(dp(14), 0, dp(8), 0);
            what.addView(text(thing ? became(item) : word("activity.kind." + kind), 15, INK));
            String memo = item.optString("memo");
            if (thing || ruled && Items.known(item)) {
                memo = whose(item) + (memo.isEmpty() ? "" : " \u00b7 " + memo);
            }
            String under = mined ? word("activity.block") + " " + item.optLong("height") : word("activity.state.waiting");
            TextView sub = text(memo.isEmpty() ? under : memo + " · " + under, 13, DIM);
            sub.setSingleLine();
            sub.setEllipsize(TextUtils.TruncateAt.END);
            what.addView(sub);
            row.addView(what, new LinearLayout.LayoutParams(0, -2, 1));
            row.addView(mono(units == 0 ? "" : (came ? "+" : "−") + coins(units), 15, came ? GREEN : INK));
            if (shown > 0) {
                View rule = new View(this);
                rule.setBackgroundColor(EDGE);
                list.addView(rule, new LinearLayout.LayoutParams(-1, dp(1)));
            }
            list.addView(row);
            shown++;
        }
        if (shown == 0) {
            list.addView(note("home.none"), gap(12));
        }
    }

    /** What became of a token or an NFT, which is named by its number: of what its maker wrote, nothing. A word of a later
     *  wallet is shown as a change. */
    private String became(JSONObject item) {
        String name = "activity.item." + item.optString("did");
        JSONObject nft = item.optJSONObject("nft");
        String what = item.optJSONObject("token") != null ? word("activity.thing.token")
            : nft != null && !nft.isNull("number") ? said("activity.thing.nft", "number", nft.optString("number")) : word("activity.thing.one");
        return said(words.containsKey(name) ? name : "activity.item.changed", "thing", what);
    }

    /** Of a token how much, and its name if it has one to show, never without who issued it, since anyone can name a
     *  token NLZ; of an NFT the issuer. */
    private static String whose(JSONObject item) {
        JSONObject token = item.optJSONObject("token");
        String issuer = cut(item.optString("issuer"));
        return token == null ? issuer
            : (token.optString("amount") + " " + token.optString("name")).trim() + " · " + issuer;
    }

    // The frame.

    /**
     * A new screen: the mark along the top (with the lock, if the wallet is open), a page that scrolls, a foot that
     * does not, and under them the bar of five with `tab` lit, or no bar when `tab` is below 0.
     */
    void frame(int tab) {
        again = null;
        asking = null;
        back = tab > 0 ? this::home : null;
        WindowManager.LayoutParams lit = getWindow().getAttributes();
        if (lit.screenBrightness != WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE) {
            lit.screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE;
            getWindow().setAttributes(lit);
        }
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(BG);
        // A touch that came through another app's window drawn over this one presses nothing.
        root.setFilterTouchesWhenObscured(true);
        LinearLayout top = new LinearLayout(this);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.setMinimumHeight(dp(64));
        top.setPadding(dp(20), dp(12), dp(14), dp(12));
        top.addView(icon(R.drawable.ic_mark, GREEN), new LinearLayout.LayoutParams(dp(24), dp(24)));
        TextView name = mono(word("mark.null"), 18, INK), end = mono(word("mark.0z"), 18, GREEN);
        name.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        end.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
        name.setPadding(dp(10), 0, 0, 0);
        top.addView(name);
        top.addView(end, new LinearLayout.LayoutParams(0, -2, 1));
        if (tab >= 0) {
            int[] drawn = {R.drawable.ic_scan, R.drawable.ic_gear, R.drawable.ic_lock};
            String[] called = {"phone.scan", "phone.settings", "phone.settings.lock"};
            Runnable[] goes = {this::scan, this::settings, () -> {
                wallet.ask("lock", (ok, code, message) -> { });
                locked();
            }};
            for (int at = 0; at < drawn.length; at++) {
                ImageView round = icon(drawn[at], INK);
                Runnable go = goes[at];
                round.setContentDescription(word(called[at]));
                round.setPadding(dp(10), dp(10), dp(10), dp(10));
                round.setBackground(pressed(box(CARD, EDGE, 99), 99));
                round.setOnClickListener(v -> go.run());
                LinearLayout.LayoutParams beside = new LinearLayout.LayoutParams(dp(40), dp(40));
                beside.leftMargin = dp(8);
                top.addView(round, beside);
            }
        }
        root.addView(top);
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setPadding(dp(20), dp(10), dp(20), dp(24));
        scroll.addView(page);
        root.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
        foot = new LinearLayout(this);
        foot.setOrientation(LinearLayout.VERTICAL);
        foot.setPadding(dp(20), dp(8), dp(20), dp(16));
        root.addView(foot);
        View five = tab < 0 ? null : bar(tab);
        bar = five;
        if (five != null) {
            root.addView(five);
        }
        // The page keeps clear of the system's bars and of the keyboard, and the bar of five gives way to it.
        root.setOnApplyWindowInsetsListener((view, insets) -> {
            int bottom = insets.getSystemWindowInsetBottom();
            boolean typing = false;
            if (Build.VERSION.SDK_INT >= 30) {
                bottom = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.ime()).bottom;
                typing = insets.isVisible(WindowInsets.Type.ime());
            }
            view.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                insets.getSystemWindowInsetRight(), bottom);
            if (five != null) {
                five.setVisibility(typing ? View.GONE : View.VISIBLE);
            }
            return insets;
        });
        error = text("", 14, WARN);
        // What was typed on the screen being left is cleared, not left in views the system may still hold.
        wipe(findViewById(android.R.id.content));
        setContentView(root);
        root.requestApplyInsets();
    }

    /** A first-run page: which of the two steps it is, its title and what it asks. */
    private void first(String title, String lead, int step) {
        frame(-1);
        LinearLayout steps = new LinearLayout(this);
        steps.setGravity(Gravity.CENTER_VERTICAL);
        for (int at = 1; at <= 2; at++) {
            View line = new View(this);
            line.setBackground(box(at <= step ? INK : EDGE2, 0, 2));
            LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(dp(28), dp(3));
            size.rightMargin = dp(6);
            steps.addView(line, size);
        }
        TextView count = cap(word("first.step") + " " + step + " " + word("first.of") + " 2");
        count.setPadding(dp(6), 0, 0, 0);
        steps.addView(count);
        page.addView(steps, gap(10));
        page.addView(title(title), gap(18));
        if (lead != null) {
            page.addView(text(word(lead), 15, MUTED), gap(8));
        }
        page.addView(error, gap(8));
    }

    /** A page with the mark, a title and a line in its middle: the lock, a payment under way, how it ended. */
    private void centred(String title, String lead) {
        frame(-1);
        foot.setVisibility(View.GONE);
        page.setGravity(Gravity.CENTER_HORIZONTAL);
        page.setPadding(dp(32), dp(56), dp(32), dp(24));
        page.addView(icon(R.drawable.ic_mark, GREEN), new LinearLayout.LayoutParams(dp(56), dp(56)));
        TextView head = title(title);
        head.setGravity(Gravity.CENTER);
        page.addView(head, gap(20));
        if (lead != null) {
            TextView under = text(word(lead), 15, MUTED);
            under.setGravity(Gravity.CENTER);
            page.addView(under, gap(8));
        }
    }

    /** One of the open wallet's five screens. */
    void open(int tab) {
        shut = false;
        frame(tab);
        foot.setVisibility(View.GONE);
    }

    /** The bar of five, at Material's sizes: 80 high, icons of 24 with a pill behind the lit one, words of 12. */
    private View bar(int lit) {
        LinearLayout five = new LinearLayout(this);
        five.setBackgroundColor(PANEL);
        five.setPadding(dp(4), 0, dp(4), 0);
        Runnable[] goes = {this::home, this::send, this::receive, this::move, this::activity};
        for (int at = 0; at < TABS.length; at++) {
            boolean here = at == lit;
            LinearLayout tab = new LinearLayout(this);
            tab.setOrientation(LinearLayout.VERTICAL);
            tab.setGravity(Gravity.CENTER);
            LinearLayout pill = new LinearLayout(this);
            pill.setGravity(Gravity.CENTER);
            pill.setBackground(here ? box(PILL, 0, 16) : null);
            pill.addView(icon(ICONS[at], here ? GREEN : DIM), new LinearLayout.LayoutParams(dp(24), dp(24)));
            tab.addView(pill, new LinearLayout.LayoutParams(dp(64), dp(32)));
            TextView label = text(word(TABS[at]), 12, here ? INK : DIM);
            label.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
            // As wide as its tab, so the word sits under the middle of its icon.
            label.setGravity(Gravity.CENTER);
            label.setSingleLine();
            label.setPadding(0, dp(4), 0, 0);
            tab.addView(label);
            Runnable go = goes[at];
            tab.setOnClickListener(v -> go.run());
            five.addView(tab, new LinearLayout.LayoutParams(0, dp(80), 1));
        }
        LinearLayout edged = new LinearLayout(this);
        edged.setOrientation(LinearLayout.VERTICAL);
        View rule = new View(this);
        rule.setBackgroundColor(EDGE);
        edged.addView(rule, new LinearLayout.LayoutParams(-1, dp(1)));
        edged.addView(five);
        return edged;
    }

    /** Starts the wallet program if it is not running. False, with the reason shown, if it cannot start. */
    private boolean begin() {
        if (wallet != null) {
            return true;
        }
        try {
            String peers = lines("peers").trim();
            File program = new File(getApplicationInfo().nativeLibraryDir, "libwallet.so");
            wallet = new Wallet(program, folder, peers.split("\\s+")[0], this::event);
            return true;
        } catch (java.io.IOException failed) {
            wrong(failed.getMessage());
            return false;
        }
    }

    /** What the wallet says unasked: the chain's state, that it locked itself, or that it ended. */
    private void event(JSONObject told, String code, String message) {
        if (told != null && "proving".equals(told.optString("event"))) {
            if (part != null && ++parts > 1) {
                part.setText(said("send.part", "n", String.valueOf(parts)));
            }
            return;
        }
        if (told == null && !"ended".equals(code)) {
            // The wallet program will not prove on this processor: said, in place of a lock with no reason.
            if ("processor".equals(code)) {
                centred("app.title", "phone.processor");
            }
            return;
        }
        // A program this app ended itself says so too: there is nothing to lock.
        if (told == null && wallet == null) {
            return;
        }
        if (told == null || "locked".equals(told.optString("event"))) {
            boolean paying = told == null && part != null;
            if (told == null && wallet != null) {
                wallet.end();
                wallet = null;
                // A payment under way ended with it: a site's request is no longer in its way.
                part = null;
            }
            // The 24 words stay up until the person says they are written down; the lock shows after.
            if (!writing) {
                locked();
            }
            if (paying) {
                // It gave no answer: the payment may have left.
                wrong(word("error.ended.paying"));
            }
            return;
        }
        if ("update".equals(told.optString("event"))) {
            old = told.optBoolean("needed");
        }
        state = told.optString("state", state);
        block = told.isNull("height") ? block : told.optLong("height");
        if (again != null) {
            again.run();
        }
    }

    // What the screens are made of.

    /** A row of a review, added to `card`: what it is on the left, its value on the right. */
    TextView line(LinearLayout card, String label, String value) {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.addView(text(word(label), 14, DIM), new LinearLayout.LayoutParams(0, -2, 1));
        TextView shown = mono(value, 14, INK);
        shown.setGravity(Gravity.END);
        shown.setMaxWidth(dp(220));
        row.addView(shown);
        card.addView(row, gap(card.getChildCount() == 0 ? 0 : 14));
        return shown;
    }

    /**
     * A balance's card, shaped like a bank card: its name and kind at the top, the amount large in the middle, the
     * mark at the foot; a gradient of `colours`.
     */
    private View balance(int which, TextView amount, View.OnClickListener more) {
        int[] colours = FACES[coloured(which)];
        int ink = Face.pale(colours) ? 0x14161a : 0xffffff;
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(new Face(colours, styled(which), dp(22), getDrawable(R.drawable.ic_mark).mutate()));
        card.setPadding(dp(22), dp(14), dp(10), dp(16));
        LinearLayout top = new LinearLayout(this);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.setMinimumHeight(dp(36));
        top.addView(icon(which == 0 ? R.drawable.ic_shield : R.drawable.ic_globe, 0xd9000000 | ink),
            new LinearLayout.LayoutParams(dp(18), dp(18)));
        TextView named = text(word(which == 0 ? "home.private" : "home.public"), 15, 0xe6000000 | ink);
        named.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        named.setPadding(dp(8), 0, 0, 0);
        top.addView(named, new LinearLayout.LayoutParams(0, -2, 1));
        if (more != null) {
            ImageView dots = icon(R.drawable.ic_more, 0xd9000000 | ink);
            dots.setPadding(dp(6), dp(6), dp(6), dp(6));
            dots.setOnClickListener(more);
            top.addView(dots, new LinearLayout.LayoutParams(dp(36), dp(36)));
        }
        card.addView(top);
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.BOTTOM);
        row.setPadding(0, dp(2), dp(12), 0);
        amount.setTextColor(0xff000000 | ink);
        amount.setTextSize(34);
        amount.setTypeface(Typeface.DEFAULT_BOLD);
        amount.setSingleLine();
        amount.setPadding(0, 0, dp(8), 0);
        row.addView(amount);
        TextView unit = text(word("unit.nlz"), 34, 0x99000000 | ink);
        unit.setSingleLine();
        row.addView(unit);
        card.addView(row);
        card.addView(new View(this), new LinearLayout.LayoutParams(-1, 0, 1));
        TextView net = mono(word("state.network.test").toUpperCase(), 10, 0x99000000 | ink);
        net.setLetterSpacing(0.12f);
        card.addView(net);
        return card;
    }

    /**
     * Two cards, the second a little behind and above the first. A sideways swipe carries the front card off and puts
     * it behind; a tap swaps them too; holding one opens its style and colour.
     */
    private View deck(View[] cards, java.util.function.IntConsumer edit) {
        FrameLayout deck = new FrameLayout(this);
        deck.setPadding(0, dp(PEEK + 2), 0, 0);
        // The card behind shows above the one in front, in the padding.
        deck.setClipToPadding(false);
        deck.setClipChildren(false);
        int wide = getResources().getDisplayMetrics().widthPixels - dp(40);
        for (View card : cards) {
            // A bank card's proportions: as tall as about five eighths of its width.
            deck.addView(card, new FrameLayout.LayoutParams(-1, wide * 5 / 8));
            // Shrunk about the middle of its top edge, so the card behind sits centred whichever it is.
            card.setPivotX(wide / 2f);
            card.setPivotY(0);
        }
        int[] front = {0};
        facing = false;
        stack(cards, front[0], false);
        float[] down = new float[2];
        boolean[] held = {false};
        Runnable hold = () -> {
            held[0] = true;
            edit.accept(front[0]);
        };
        deck.setOnTouchListener((v, e) -> {
            View ahead = cards[front[0]];
            float dx = e.getX() - down[0], dy = e.getY() - down[1];
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    down[0] = e.getX();
                    down[1] = e.getY();
                    held[0] = false;
                    v.postDelayed(hold, 600);
                    return true;
                case MotionEvent.ACTION_MOVE:
                    if (Math.abs(dx) > dp(8) || Math.abs(dy) > dp(8)) {
                        v.removeCallbacks(hold);
                    }
                    // Sideways, the card follows the finger and the page does not scroll under it.
                    if (Math.abs(dx) > Math.abs(dy)) {
                        v.getParent().requestDisallowInterceptTouchEvent(true);
                        ahead.setTranslationX(dx);
                        ahead.setRotation(dx / wide * 6);
                    }
                    return true;
                case MotionEvent.ACTION_UP:
                    v.removeCallbacks(hold);
                    if (held[0]) {
                        return true;
                    }
                    boolean flung = Math.abs(dx) > dp(64), tapped = Math.abs(dx) < dp(8) && Math.abs(dy) < dp(8);
                    if (flung || tapped) {
                        float out = (dx < 0 ? -1 : 1) * wide;
                        ahead.animate().translationX(out).rotation(0).setDuration(140).withEndAction(() -> {
                            front[0] = 1 - front[0];
                            facing = front[0] == 1;
                            stack(cards, front[0], true);
                        });
                        v.performClick();
                    } else {
                        ahead.animate().translationX(0).rotation(0).setDuration(160);
                    }
                    return true;
                case MotionEvent.ACTION_CANCEL:
                    v.removeCallbacks(hold);
                    ahead.animate().translationX(0).rotation(0).setDuration(160);
                    return true;
                default:
                    return false;
            }
        });
        return deck;
    }

    /** Puts `cards[front]` in front at full size and the other behind it, smaller and raised. */
    private void stack(View[] cards, int front, boolean moving) {
        View ahead = cards[front], behind = cards[1 - front];
        behind.setElevation(0);
        ahead.setElevation(dp(4));
        ahead.bringToFront();
        long time = moving ? 220 : 0;
        ahead.animate().translationX(0).translationY(0).rotation(0).scaleX(1).scaleY(1).setDuration(time);
        behind.animate().translationX(0).translationY(-dp(PEEK)).rotation(0).scaleX(0.9f).scaleY(0.9f).setDuration(time);
    }

    /** Which of `FACES` balance `which` (0 private, 1 public) wears: the one chosen, or green and blue. */
    private int coloured(int which) {
        return Math.floorMod(getSharedPreferences(LOOK, MODE_PRIVATE).getInt("card" + which, which == 0 ? 2 : 3),
            FACES.length);
    }

    /** The style of balance `which`'s card, one of `Face`'s three. */
    private int styled(int which) {
        return Math.floorMod(getSharedPreferences(LOOK, MODE_PRIVATE).getInt("style" + which, Face.LARGE), 3);
    }

    /** Whether the light theme is chosen; dark until it is. */
    private boolean light() {
        return "light".equals(getSharedPreferences(LOOK, MODE_PRIVATE).getString("theme", "dark"));
    }

    /** `colour`, a little darker: the foot of a tile that has it at its top. */
    private static int shade(int colour) {
        return 0xff000000 | ((colour >> 16 & 255) * 4 / 5) << 16 | ((colour >> 8 & 255) * 4 / 5) << 8
            | (colour & 255) * 4 / 5;
    }

    /** The screen's colours, dark or light as chosen. */
    private void paint() {
        boolean light = light();
        if (light) {
            // The explorer's light colours: white panels on a pale ground, its blue for what is pressed.
            BG = 0xfff8f9fa; PANEL = 0xffffffff; CARD = 0xffffffff; EDGE = 0xffe9ecef; EDGE2 = 0xffdee2e6;
            FIELD = 0xffeef1f4; GREEN = 0xff0784c3; HEAD = 0xff212529; INK = 0xff212529; MUTED = 0xff6c757d;
            DIM = 0xff8c98a4; WARN = 0xffcf3a24; ON_GREEN = 0xffffffff; PILL = 0xffd9edf8; HINT = 0xff8c98a4;
        } else {
            BG = 0xff0c0c0c; PANEL = 0xff111211; CARD = 0xff181a18; EDGE = 0xff272a27; EDGE2 = 0xff343734;
            FIELD = 0xff262926; GREEN = 0xff3ee6b0; HEAD = 0xffffffff; INK = 0xfff1f3f1; MUTED = 0xffa3a19b;
            DIM = 0xff8a8f8b; WARN = 0xffff6a55; ON_GREEN = 0xff03140a; PILL = 0xff1d3a31; HINT = 0xff7a7c78;
        }
        getWindow().setStatusBarColor(BG);
        getWindow().setNavigationBarColor(BG);
        getWindow().getDecorView().setBackgroundColor(BG);
        int bars = light ? View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR : 0;
        getWindow().getDecorView().setSystemUiVisibility(bars);
    }

    /** A balance's card, shown as it is, with its three styles and its colours to choose from; `from` is the way back. */
    private void cardEdit(int which, Runnable from) {
        open(TABS.length);
        back = from;
        page.addView(title("phone.look.card" + which));
        int wide = getResources().getDisplayMetrics().widthPixels - dp(40);
        page.addView(balance(which, text(last[which], 34, HEAD), null), tall(wide * 5 / 8, 20));
        android.content.SharedPreferences look = getSharedPreferences(LOOK, MODE_PRIVATE);
        LinearLayout styles = panel("phone.look.style");
        LinearLayout three = new LinearLayout(this);
        for (int style = 0; style < 3; style++) {
            View thumb = new View(this);
            thumb.setBackground(new Face(FACES[coloured(which)], style, dp(8), getDrawable(R.drawable.ic_mark).mutate()));
            FrameLayout ring = new FrameLayout(this);
            ring.setPadding(dp(4), dp(4), dp(4), dp(4));
            ring.setBackground(style == styled(which) ? box(0, HEAD, 12) : null);
            int side = (wide - dp(32) - dp(16)) / 3;
            ring.addView(thumb, new FrameLayout.LayoutParams(-1, side * 5 / 8));
            int it = style;
            ring.setOnClickListener(v -> {
                look.edit().putInt("style" + which, it).apply();
                cardEdit(which, from);
            });
            LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(0, -2, 1);
            size.rightMargin = style < 2 ? dp(8) : 0;
            three.addView(ring, size);
        }
        styles.addView(three, gap(12));
        LinearLayout colours = panel("phone.look.colour");
        LinearLayout line = null;
        for (int at = 0; at < FACES.length; at++) {
            if (at % 6 == 0) {
                line = new LinearLayout(this);
                colours.addView(line, gap(12));
            }
            GradientDrawable dot = new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, FACES[at]);
            dot.setShape(GradientDrawable.OVAL);
            View swatch = new View(this);
            swatch.setBackground(dot);
            FrameLayout ring = new FrameLayout(this);
            ring.setPadding(dp(4), dp(4), dp(4), dp(4));
            GradientDrawable round = new GradientDrawable();
            round.setShape(GradientDrawable.OVAL);
            round.setStroke(dp(2), at == coloured(which) ? HEAD : 0);
            ring.setBackground(round);
            ring.addView(swatch, new FrameLayout.LayoutParams(-1, -1));
            int it = at;
            ring.setOnClickListener(v -> {
                look.edit().putInt("card" + which, it).apply();
                cardEdit(which, from);
            });
            int side = (wide - dp(32)) / 6;
            line.addView(ring, new LinearLayout.LayoutParams(side, side));
        }
    }

    /** A panel of Settings with its name at the top, for what is chosen by its look. */
    private LinearLayout panel(String name) {
        LinearLayout panel = new LinearLayout(this);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setBackground(box(CARD, EDGE, 18));
        panel.setPadding(dp(16), dp(14), dp(16), dp(16));
        panel.addView(text(word(name), 14, MUTED));
        page.addView(panel, gap(16));
        return panel;
    }

    /** A layout `high` tall and as wide as the page, `above` below what comes before it. */
    private LinearLayout.LayoutParams tall(int high, int above) {
        LinearLayout.LayoutParams size = new LinearLayout.LayoutParams(-1, high);
        size.topMargin = dp(above);
        return size;
    }

    LinearLayout card() {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(box(CARD, EDGE, 18));
        card.setPadding(dp(18), dp(18), dp(18), dp(18));
        return card;
    }

    /** One of the two ways to begin: what it is, what follows, and an arrow. */
    private View choice(String title, String line, View.OnClickListener chosen) {
        LinearLayout card = new LinearLayout(this);
        card.setGravity(Gravity.CENTER_VERTICAL);
        card.setBackground(pressed(box(CARD, EDGE, 16), 16));
        card.setPadding(dp(18), dp(16), dp(14), dp(16));
        LinearLayout said = new LinearLayout(this);
        said.setOrientation(LinearLayout.VERTICAL);
        TextView head = text(word(title), 16, HEAD);
        head.setTypeface(Typeface.DEFAULT_BOLD);
        said.addView(head);
        if (line != null) {
            said.addView(text(line, 14, MUTED), gap(2));
        }
        card.addView(said, new LinearLayout.LayoutParams(0, -2, 1));
        card.addView(icon(R.drawable.ic_right, DIM), new LinearLayout.LayoutParams(dp(20), dp(20)));
        card.setOnClickListener(chosen);
        return card;
    }

    /** Two ways side by side on a track, `first` saying which is taken. */
    private View toggle(String one, String two, boolean first, View.OnClickListener left, View.OnClickListener right) {
        LinearLayout track = new LinearLayout(this);
        track.setBackground(box(PANEL, EDGE, 12));
        track.setPadding(dp(4), dp(4), dp(4), dp(4));
        String[] names = {one, two};
        for (int at = 0; at < 2; at++) {
            boolean taken = (at == 0) == first;
            TextView way = text(word(names[at]), 14, taken ? HEAD : DIM);
            way.setGravity(Gravity.CENTER);
            way.setPadding(dp(6), dp(10), dp(6), dp(10));
            way.setBackground(taken ? box(FIELD, FIELD, 9) : null);
            way.setOnClickListener(at == 0 ? left : right);
            track.addView(way, new LinearLayout.LayoutParams(0, -2, 1));
        }
        return track;
    }

    /**
     * A labelled field, added to `into`; `secret` hides what is typed. No field's text is the keyboard's to learn
     * from or suggest: a payee and a memo are as private as the passphrase is secret.
     */
    EditText field(LinearLayout into, String label, boolean secret) {
        into.addView(cap(label), gap(16));
        EditText typed = new EditText(this);
        typed.setTextColor(INK);
        typed.setHintTextColor(HINT);
        typed.setTextSize(15);
        typed.setBackground(box(FIELD, FIELD, 12));
        typed.setPadding(dp(16), dp(15), dp(16), dp(15));
        typed.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            | (secret ? InputType.TYPE_TEXT_VARIATION_PASSWORD : 0));
        typed.setImeOptions(EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        into.addView(typed, gap(8));
        return typed;
    }

    /**
     * Marks `view` as showing a word of a wallet's 24: read out by a screen reader, and by no other service that asks
     * to see the screen.
     */
    private static void sensitive(View view) {
        if (Build.VERSION.SDK_INT >= 34) {
            view.setAccessibilityDataSensitive(View.ACCESSIBILITY_DATA_SENSITIVE_YES);
        }
    }

    /** One of the 24 boxes of a wallet to restore, added to `line`: its number and the word typed. */
    private EditText cell(LinearLayout line, int number, int column) {
        LinearLayout cell = new LinearLayout(this);
        cell.setGravity(Gravity.CENTER_VERTICAL);
        cell.setBackground(box(FIELD, FIELD, 10));
        cell.setPadding(dp(10), 0, dp(4), 0);
        TextView count = mono(String.valueOf(number), 11, DIM);
        count.setMinWidth(dp(18));
        cell.addView(count);
        EditText typed = new EditText(this);
        typed.setTextColor(INK);
        typed.setTextSize(14);
        typed.setTypeface(Typeface.MONOSPACE);
        typed.setBackground(null);
        typed.setSingleLine();
        typed.setPadding(0, dp(10), 0, dp(10));
        typed.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        typed.setImeOptions(EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        sensitive(typed);
        // A word is never selected to be copied or cut; it can still be pasted in.
        typed.setCustomSelectionActionModeCallback(new android.view.ActionMode.Callback() {
            @Override
            public boolean onCreateActionMode(android.view.ActionMode mode, android.view.Menu menu) {
                return false;
            }

            @Override
            public boolean onPrepareActionMode(android.view.ActionMode mode, android.view.Menu menu) {
                return false;
            }

            @Override
            public boolean onActionItemClicked(android.view.ActionMode mode, android.view.MenuItem item) {
                return false;
            }

            @Override
            public void onDestroyActionMode(android.view.ActionMode mode) { }
        });
        cell.addView(typed, new LinearLayout.LayoutParams(0, -2, 1));
        LinearLayout.LayoutParams third = new LinearLayout.LayoutParams(0, -2, 1);
        third.leftMargin = column == 0 ? 0 : dp(6);
        line.addView(cell, third);
        return typed;
    }

    /** Two buttons along the foot: the way back, and beside it, wider, the way on. */
    void buttons(TextView back, TextView on) {
        LinearLayout row = new LinearLayout(this);
        row.addView(back, new LinearLayout.LayoutParams(0, -2, 1));
        LinearLayout.LayoutParams wide = new LinearLayout.LayoutParams(0, -2, 2);
        wide.leftMargin = dp(10);
        row.addView(on, wide);
        foot.addView(row);
    }

    /** The green button: the one that acts. */
    TextView act(String label, View.OnClickListener pressed) {
        TextView button = plain(label, pressed);
        // A press through another app's window over part of this one, such as over a payee and an amount, is no press.
        button.setOnTouchListener((pressedOn, touch) -> Build.VERSION.SDK_INT >= 29
            && (touch.getFlags() & MotionEvent.FLAG_WINDOW_IS_PARTIALLY_OBSCURED) != 0);
        button.setTextColor(ON_GREEN);
        button.setTypeface(Typeface.DEFAULT_BOLD);
        button.setBackground(pressed(box(GREEN, GREEN, 12), 12));
        return button;
    }

    /** A button: text in the middle of a rounded box, faint while it cannot be pressed. */
    TextView plain(String label, View.OnClickListener pressed) {
        TextView button = new TextView(this) {
            @Override
            public void setEnabled(boolean enabled) {
                super.setEnabled(enabled);
                setAlpha(enabled ? 1f : 0.4f);
            }
        };
        button.setText(word(label));
        button.setTextSize(15);
        button.setTextColor(INK);
        button.setGravity(Gravity.CENTER);
        button.setPadding(dp(16), dp(14), dp(16), dp(14));
        button.setBackground(pressed(box(CARD, EDGE, 12), 12));
        button.setOnClickListener(pressed);
        return button;
    }

    TextView title(String name) {
        TextView head = text(word(name), 24, HEAD);
        head.setTypeface(Typeface.DEFAULT_BOLD);
        return head;
    }

    private TextView heading(String name) {
        TextView head = text(word(name), 16, HEAD);
        head.setTypeface(Typeface.DEFAULT_BOLD);
        return head;
    }

    /** A small label in capitals: the word `name`, or `name` itself if it is no word's name. */
    TextView cap(String name) {
        TextView cap = mono(word(name).toUpperCase(), 11, DIM);
        cap.setLetterSpacing(0.1f);
        return cap;
    }

    TextView note(String name) {
        return text(word(name), 13, MUTED);
    }

    private TextView mono(String shown, int size, int color) {
        TextView text = text(shown, size, color);
        text.setTypeface(Typeface.MONOSPACE);
        return text;
    }

    TextView text(String shown, int size, int color) {
        TextView text = new TextView(this);
        text.setText(shown);
        text.setTextSize(size);
        text.setTextColor(color);
        return text;
    }

    private ImageView icon(int drawn, int color) {
        ImageView icon = new ImageView(this);
        icon.setImageResource(drawn);
        icon.setImageTintList(ColorStateList.valueOf(color));
        return icon;
    }

    void wrong(String said) {
        TextView into = error;
        into.setText(said);
        // On a long page it stands below what is in view.
        into.post(() -> into.requestRectangleOnScreen(new Rect(0, 0, into.getWidth(), into.getHeight())));
    }

    /** The last block the wallet has read, or below 0. */
    long block() {
        return block;
    }

    /** The theme's colours, as they are now. */
    int ink() {
        return INK;
    }

    int dim() {
        return DIM;
    }

    int edge() {
        return EDGE;
    }

    int warn() {
        return WARN;
    }

    /** A rounded box of `fill`, with an edge unless `edge` is 0. */
    private GradientDrawable box(int fill, int edge, int radius) {
        GradientDrawable box = new GradientDrawable();
        box.setColor(fill);
        if (edge != 0) {
            box.setStroke(dp(1), edge);
        }
        box.setCornerRadius(dp(radius));
        return box;
    }

    /** `under` with a ripple over it where it is pressed, kept within its corners. */
    private Drawable pressed(Drawable under, int radius) {
        return new RippleDrawable(ColorStateList.valueOf(HEAD & 0x33ffffff), under, box(0xffffffff, 0, radius));
    }

    LinearLayout.LayoutParams gap(int above) {
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(-1, -2);
        params.topMargin = dp(above);
        return params;
    }

    int dp(int size) {
        return Math.round(size * getResources().getDisplayMetrics().density);
    }

    /** Clears every field under `view`. */
    private static void wipe(View view) {
        if (view instanceof EditText) {
            ((EditText) view).getText().clear();
        } else if (view instanceof android.view.ViewGroup) {
            android.view.ViewGroup group = (android.view.ViewGroup) view;
            for (int at = 0; at < group.getChildCount(); at++) {
                wipe(group.getChildAt(at));
            }
        }
    }

    /** Whether every letter typed is ASCII: the wallet seals words under ASCII alone, so the passphrase can be typed
     *  again on any keyboard. */
    private static boolean ascii(CharSequence typed) {
        for (int i = 0; i < typed.length(); i++) {
            if (typed.charAt(i) > 127) {
                return false;
            }
        }
        return true;
    }

    /** How many characters of `typed` count, as the wallet counts them: spaces at either end are no part of it. */
    private static int kept(CharSequence typed) {
        int start = 0, end = typed.length();
        while (start < end && blank(typed.charAt(start))) {
            start++;
        }
        while (end > start && blank(typed.charAt(end - 1))) {
            end--;
        }
        return end - start;
    }

    /** Whether `c` is a space the wallet trims, as Rust's `str::trim` does: no-break spaces too. */
    private static boolean blank(char c) {
        return Character.isWhitespace(c) || Character.isSpaceChar(c);
    }

    /** What is typed in `field`, as characters of its own, the field cleared. */
    static char[] taken(EditText field) {
        char[] typed = new char[field.length()];
        field.getText().getChars(0, typed.length, typed, 0);
        field.getText().clear();
        return typed;
    }

    /** Whether `one` and `two` are the same text, read where they lie: a passphrase is copied into no string. */
    private static boolean same(CharSequence one, CharSequence two) {
        int differ = one.length() ^ two.length();
        for (int at = 0; at < Math.min(one.length(), two.length()); at++) {
            differ |= one.charAt(at) ^ two.charAt(at);
        }
        return differ == 0;
    }

    /**
     * Whether this processor has the AES instructions: false only where the kernel lists its features without
     * them. A phone that does not tell is let on; the wallet program checks for itself and refuses if it must.
     */
    private static boolean fast() {
        try (BufferedReader read = new BufferedReader(new java.io.FileReader("/proc/cpuinfo"))) {
            for (String line = read.readLine(); line != null; line = read.readLine()) {
                if (line.startsWith("Features")) {
                    return (" " + line.substring(line.indexOf(':') + 1) + " ").contains(" aes ");
                }
            }
        } catch (java.io.IOException unread) {
            // Not told.
        }
        return true;
    }

    /**
     * Takes away a new wallet whose words were never ticked as written down: it was shown to no one and paid by no one,
     * and its words are shown once. Its program may have ended before it gave them.
     */
    private void unshown() {
        if (!unwritten().exists()) {
            return;
        }
        if (wallet != null) {
            wallet.end();
            wallet = null;
        }
        File[] all = folder.listFiles();
        for (File file : all == null ? new File[0] : all) {
            file.delete();
        }
    }

    /** The mark of a new wallet whose 24 words are not yet ticked as written down. */
    private File unwritten() {
        return new File(folder, "unwritten");
    }

    // Words and amounts.

    /** An address cut to its ends. */
    static String cut(String address) {
        int end = address.length();
        return end > 22 ? address.substring(0, 12) + "\u2026" + address.substring(end - 6) : address;
    }

    String word(String name) {
        String word = words.get(name);
        return word == null ? name : word;
    }

    /** The word `name` with each `{key}` filled: `filled` is a key then its value, and so on. */
    String said(String name, String... filled) {
        String said = word(name);
        for (int at = 0; at < filled.length; at += 2) {
            said = said.replace("{" + filled[at] + "}", filled[at + 1]);
        }
        return said;
    }

    private void read(String asset) {
        for (String line : lines(asset).split("\n")) {
            int colon = line.indexOf(": ");
            if (colon > 0) {
                words.put(line.substring(0, colon), line.substring(colon + 2).trim());
            }
        }
    }

    private String lines(String asset) {
        StringBuilder all = new StringBuilder();
        try (BufferedReader read =
                new BufferedReader(new InputStreamReader(getAssets().open(asset), StandardCharsets.UTF_8))) {
            for (String line = read.readLine(); line != null; line = read.readLine()) {
                all.append(line).append('\n');
            }
        } catch (java.io.IOException missing) {
            // An asset the app was built without: its words show as their names.
        }
        return all.toString();
    }

    /** Units as NLZ, with no zeros at the end. */
    static String coins(long units) {
        String part = String.format("%08d", units % COIN).replaceAll("0+$", "");
        return units / COIN + (part.isEmpty() ? "" : "." + part);
    }

    /** NLZ typed as text, in units; null if it is no amount. */
    static Long units(String typed) {
        if (!typed.trim().matches("\\d{1,8}(\\.\\d{1,8})?")) {
            return null;
        }
        String[] parts = typed.trim().split("\\.");
        String part = parts.length > 1 ? (parts[1] + "00000000").substring(0, 8) : "0";
        return Long.parseLong(parts[0]) * COIN + Long.parseLong(part);
    }
}
