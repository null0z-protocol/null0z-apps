# Null0z apps

The Null0z desktop app: a wallet first, and a node beside it, for Windows and Linux.

The app for Android phones is in [`android`](android).

Issues and pull requests go to [null0z-protocol/null0z](https://github.com/null0z-protocol/null0z).

## What it does

- The first run makes or restores a wallet and seals its 24 words under a passphrase; each run after opens with
  the passphrase onto Home.
- It drives the coin's `wallet` program, shipped beside it: once open, as `wallet serve`, which holds the wallet,
  so the app keeps no key. It asks for the passphrase again for each payment.
- Send, Receive, Move between the private and the public balance, and Activity; running a node, mining
  and running a relay.
- Lists tokens and NFTs, and gives, sells and buys them; follows private contracts, pays into them and calls them.
- Shows an NFT's picture and what its card says. The files come from its maker's address and are opened by a program
  apart, [`picture`](picture), which has none of the wallet's words.
- Signs in to a site, or approves what a site asks, from the site's `nlz:` link. On Windows the app notes itself as the
  program that opens such links, for the current user.

## Building

The app links one crate of the coin, `rpc`, by path, and the program for pictures another, `nft`, so a clone of
[null0z](https://github.com/null0z-protocol/null0z) sits beside this one in a folder named `coin`:

```
git clone https://github.com/null0z-protocol/null0z coin
git clone https://github.com/null0z-protocol/null0z-apps
cd null0z-apps
cargo build --release
cargo build --release --manifest-path picture/Cargo.toml
```

The program is `null0z`. It expects the coin's `wallet` and `node` programs in the same folder, and `null0z-picture` from
`picture/target/release`; without that one an NFT shows no picture.

## Security

Report a vulnerability privately through `null0z`'s Security tab ("Report a vulnerability"), not in public.

## Licence

MIT.
