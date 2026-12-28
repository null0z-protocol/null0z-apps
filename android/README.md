# Null0z for Android

The Null0z wallet for phones: Android 9 and later, 64-bit ARM.

## What it does

- The first run makes or restores a wallet and seals its 24 words under a passphrase. The passphrase opens the
  wallet, and is asked for again for each payment and each request from a site.
- Send, Receive, Move between the private and the public balance, and Activity.
- Lists tokens and NFTs, and gives, sells and buys them; follows private contracts, pays into them and calls them.
- Shows an NFT's picture and what its card says. The files come from its maker's address and are opened by a program
  apart, in a process that Android gives no file, no network and no permission.
- A site can ask the wallet to sign in or to approve something, by a link on the phone or a code scanned from
  another screen. The wallet says which site asks and what for.
- It runs the coin's `wallet` program, packed as `libwallet.so`, and asks it in JSON lines, so the app itself holds
  no key.

## Building

Java and Android's own tools, with no other library: JDK 21, the SDK's platform 36 and build tools 36.0.0, and NDK
r30 for the two programs. They lie in one folder, as `jdk`, `sdk` and `android-ndk-r30`.

```
export ANDROID_TOOLS=<that folder>
COIN=<the coin's folder> REV=<the release's commit> sh wallet.sh
COIN=<the coin's folder> REV=<the release's commit> DESKTOP=<the desktop app's folder> sh picture.sh
sh build.sh
```

`wallet.sh` builds the wallet program from the coin at that commit, `picture.sh` the one that opens pictures from the
desktop app's folder `picture`, `build.sh` the app: `build/aligned.apk` before it is signed, and `build/null0z.apk`
signed with a key made on the spot, for a phone of one's own. No date and no folder of the computer that built it stands
in `aligned.apk`.

## Licence

MIT.
