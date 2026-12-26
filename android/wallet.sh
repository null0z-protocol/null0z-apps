#!/bin/sh
# Builds the coin's `wallet` for arm64 Android, for the public test network, into lib/arm64-v8a/libwallet.so;
# or with ABI=x86_64, for the emulator, into lib/x86_64/libwallet.so.
# Run from a shell with the coin's build environment. COIN names the coin's folder.
# +aes: the prover's carry-less multiplication (PMULL), three times the speed on a phone. The app refuses to
# start on a processor without it, where that code would end in an illegal instruction.
set -e
HERE=$(cd "$(dirname "$0")" && pwd); COIN=${COIN:?the folder of the coin}; T=${ANDROID_TOOLS:?the folder of the tools}
SRC=$T/src-coin; N=$T/android-ndk-r30; B=$N/toolchains/llvm/prebuilt/windows-x86_64
export ANDROID_NDK_ROOT=$(cygpath -m $N) CMAKE_GENERATOR="MinGW Makefiles"
if [ "$ABI" = x86_64 ]; then R=x86_64; U=X86_64; D=x86_64; F=""; else R=aarch64; U=AARCH64; D=arm64-v8a; F="-C target-feature=+aes"; fi
export CC_${R}_linux_android=$(cygpath -m $B/bin/${R}-linux-android28-clang.cmd)
export CXX_${R}_linux_android=$(cygpath -m $B/bin/${R}-linux-android28-clang++.cmd)
export AR_${R}_linux_android=$(cygpath -m $B/bin/llvm-ar.exe)
export CARGO_TARGET_${U}_LINUX_ANDROID_LINKER=$(cygpath -m $B/bin/${R}-linux-android28-clang.cmd)
# Where the tools, the crates and the coin's source lie on this computer is written as "tools", "cargo" and "null0z", in
# Rust and in C++, so that the same commit builds the same bytes anywhere. Of two that fit, the later one counts.
MAP= REMAP=
for at in "$T=tools" "${CARGO_HOME:-$HOME/.cargo}=cargo" "$SRC=null0z"; do
  for as in -w -m; do
    from=$(cygpath $as "${at%=*}")
    MAP="$MAP -ffile-prefix-map=$from=${at##*=}"; REMAP="$REMAP --remap-path-prefix=$from=${at##*=}"
  done
done
export CFLAGS_${R}_linux_android="$MAP" CXXFLAGS_${R}_linux_android="$MAP"
mkdir -p $T/stub; [ -f $T/stub/libadvapi32.a ] || printf '!<arch>\n' > $T/stub/libadvapi32.a
# The C++ runtime linked in; an empty stand-in for a Windows library RandomX's build script names from the host;
# compiler-rt's builtins, which give RandomX's JIT its cache flush.
export CARGO_TARGET_${U}_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-lc++_static -C link-arg=-lc++abi \
-L native=$(cygpath -m $T/stub) \
-C link-arg=$(cygpath -m $B/lib/clang/21/lib/linux/libclang_rt.builtins-${R}-android.a) \
$REMAP $F"
# The coin as committed, not as its folder happens to stand: work under way there has made a wallet the network's
# nodes drop.
rm -rf $SRC; mkdir -p $SRC
# REV names the commit; the release the network's nodes run is the one to name.
(cd $COIN && git archive ${REV:-HEAD}) | tar -x -C $SRC
cd $SRC
# The program is stripped after the build, on the copy below.
export CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
cargo build --release --locked --offline --target ${R}-linux-android -p wallet \
  --features wallet/public-test-network --target-dir $(cygpath -m $T/target-aes)
mkdir -p $HERE/lib/$D
cp $T/target-aes/${R}-linux-android/release/wallet $HERE/lib/$D/libwallet.so
$B/bin/llvm-strip.exe $(cygpath -m $HERE/lib/$D/libwallet.so)
(cd $COIN && git log -1 --format='wallet built from the coin at %h' ${REV:-HEAD}) > $HERE/lib/built-from
cat $HERE/lib/built-from
