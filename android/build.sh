#!/bin/sh
# Builds build/null0z.apk (with SHOTS=1, build/null0z-shots.apk) with the SDK's own tools: no Gradle, no library from anywhere. The wallet program is
# the coin's `wallet`, built for aarch64-linux-android and given as the first argument (kept in lib/, not in git); the one
# that opens NFTs' pictures is what picture.sh left there.
set -e
cd "$(dirname "$0")"
T=${ANDROID_TOOLS:?the folder of the tools}
SDK=$T/sdk; BT=$SDK/build-tools/36.0.0; JAR=$SDK/platforms/android-36/android.jar
export JAVA_HOME=${JAVA_HOME:-$(ls -d $T/jdk/jdk-*)}; J=$JAVA_HOME/bin
[ -n "$1" ] && { mkdir -p lib/arm64-v8a; cp "$1" lib/arm64-v8a/libwallet.so; }
[ -f lib/arm64-v8a/libwallet.so ] || { echo "give the arm64 wallet program as the first argument"; exit 1; }
[ -f lib/arm64-v8a/libpicture.so ] || { echo "build the program for pictures first: picture.sh"; exit 1; }
rm -rf build; mkdir -p build/gen build/classes build/dex
# A build whose screens can be pictured is an app of its own, so it is never installed over a wallet, and on the
# phone it is told apart by its name and an orange icon: no one takes it for the wallet that keeps screens unpictured.
cp -r res build/res; cp AndroidManifest.xml build/
NAMED=; [ "$SHOTS" = 1 ] && {
  NAMED="--rename-manifest-package org.null0z.wallet.shots"
  sed -i 's/android:label="Null0z"/android:label="Null0z shots"/' build/AndroidManifest.xml
  printf '<resources>\n    <color name="shots">#ffff8a1f</color>\n</resources>\n' > build/res/values/shots.xml
  sed -i 's/@color\/bg/@color\/shots/' build/res/drawable/launcher.xml
}
"$BT/aapt2" compile --dir build/res -o build/res.zip
"$BT/aapt2" link -o build/base.apk -I "$JAR" --manifest build/AndroidManifest.xml -A assets --java build/gen $NAMED build/res.zip
# SHOTS=1 makes a build whose screens can be pictured, for looking at the design. Never one for a wallet with coins.
printf 'package org.null0z.wallet;\n\nfinal class Built {\n    static final boolean SHOTS = %s;\n}\n' \
  "$([ "$SHOTS" = 1 ] && echo true || echo false)" > build/gen/org/null0z/wallet/Built.java
"$J/javac" -nowarn --release 11 -cp "$JAR" -d build/classes build/gen/org/null0z/wallet/*.java src/org/null0z/wallet/*.java
"$J/java" -cp "$BT/lib/d8.jar" com.android.tools.r8.D8 --release --min-api 28 --lib "$JAR" --output build/dex $(find build/classes -name '*.class')
# One date in the package, so that the same source packs the same bytes at any time.
cp build/base.apk build/unsigned.apk
"$J/jar" --update --date=1980-01-01T00:00:02Z --file build/unsigned.apk $(ls lib/*/libwallet.so lib/*/libpicture.so) -C build/dex classes.dex
"$BT/zipalign" -f -P 16 4 build/unsigned.apk build/aligned.apk
# A key for test builds alone, made here once and never committed. A release is signed with the project's key.
[ -f debug.keystore ] || "$J/keytool" -genkeypair -keystore debug.keystore -storepass android -keypass android \
  -alias debug -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Null0z test build" >/dev/null 2>&1
# A build whose screens can be pictured has a name of its own, and no other build lies beside it.
OUT=build/null0z.apk; [ "$SHOTS" = 1 ] && OUT=build/null0z-shots.apk
"$J/java" -jar "$BT/lib/apksigner.jar" sign --ks debug.keystore --ks-pass pass:android --out $OUT build/aligned.apk
"$J/java" -jar "$BT/lib/apksigner.jar" verify $OUT && ls -la $OUT
