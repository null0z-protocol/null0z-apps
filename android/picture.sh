#!/bin/sh
# Builds the program that opens an NFT's card and pictures, `picture` of the desktop app, for arm64 Android into
# lib/arm64-v8a/libpicture.so; or with ABI=x86_64, for the emulator, into lib/x86_64/libpicture.so.
# DESKTOP and COIN name the folders of the desktop app and of the coin, DESKTOP_REV and REV the commit of each. It builds
# in WORK, the folder of the tools if none is named. All of it is Rust: no C compiler is asked for, only the linker.
set -e
HERE=$(cd "$(dirname "$0")" && pwd); T=${ANDROID_TOOLS:?the folder of the tools}; WORK=${WORK:-$T}
COIN=${COIN:?the folder of the coin}; DESKTOP=${DESKTOP:?the folder of the desktop app}
SRC=$WORK/src-picture; B=$T/android-ndk-r30/toolchains/llvm/prebuilt/windows-x86_64
if [ "$ABI" = x86_64 ]; then R=x86_64; U=X86_64; D=x86_64; else R=aarch64; U=AARCH64; D=arm64-v8a; fi
export CARGO_TARGET_${U}_LINUX_ANDROID_LINKER=$(cygpath -m $B/bin/${R}-linux-android28-clang.cmd)
# As in wallet.sh: no folder of this computer stands in the program.
REMAP=
for at in "${CARGO_HOME:-$HOME/.cargo}=cargo" "$SRC=null0z"; do
  for as in -w -m; do REMAP="$REMAP --remap-path-prefix=$(cygpath $as "${at%=*}")=${at##*=}"; done
done
export CARGO_TARGET_${U}_LINUX_ANDROID_RUSTFLAGS="$REMAP"
# Both as committed, and beside each other as the program's Cargo.toml has them.
rm -rf $SRC; mkdir -p $SRC/coin $SRC/desktop
(cd $COIN && git archive ${REV:-HEAD}) | tar -x -C $SRC/coin
(cd $DESKTOP && git archive ${DESKTOP_REV:-HEAD} picture) | tar -x -C $SRC/desktop
cd $SRC/desktop/picture
cargo build --release --locked --offline --target ${R}-linux-android --target-dir $(cygpath -m $WORK/target-picture)
mkdir -p $HERE/lib/$D
cp $WORK/target-picture/${R}-linux-android/release/null0z-picture $HERE/lib/$D/libpicture.so
{ cd $DESKTOP && git log -1 --format='picture built from the desktop app at %h' ${DESKTOP_REV:-HEAD}
  cd $COIN && git log -1 --format='and the coin at %h' ${REV:-HEAD}; } > $HERE/lib/picture-from
cat $HERE/lib/picture-from
