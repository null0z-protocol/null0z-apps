# Null0z for Android

The Null0z wallet for phones: Android 9 and later, 64-bit ARM.

## What it does

- The first run makes or restores a wallet and seals its 24 words under a passphrase. The passphrase opens the
  wallet, and is asked for again for each payment and each request from a site.
- Send, Receive, Move between the private and the public balance, and Activity.
- Lists tokens and NFTs, and gives, sells and buys them; follows private contracts, pays into them and calls them.
- A site can ask the wallet to sign in or to approve something, by a link on the phone or a code scanned from
  another screen. The wallet says which site asks and what for.
- It runs the coin's `wallet` program, packed as `libwallet.so`, and asks it in JSON lines, so the app itself holds
  no key.

## Building

Java and Android's own tools, with no other library: JDK 21, the SDK's platform 36 and build tools 36.0.0, and NDK
r30 for the wallet program. They lie in one folder, as `jdk`, `sdk` and `android-ndk-r30`.

```
export ANDROID_TOOLS=<that folder>
COIN=<the coin's folder> REV=<the release's commit> sh wallet.sh
sh build.sh
```

`wallet.sh` builds the wallet program from the coin at that commit, `build.sh` the app: `build/aligned.apk` before it
is signed, and `build/null0z.apk` signed with a key made on the spot, for a phone of one's own. No date and no folder
of the computer that built it stands in `aligned.apk`.

## Licence

MIT.
