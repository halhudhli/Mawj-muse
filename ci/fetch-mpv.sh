#!/usr/bin/env bash
# بوابة مكتبة mpv: تنزيل AAR مثبّت البصمة، أخذ .so arm64 فقط دون غلاف Kotlin.
set -euo pipefail
cd "$(dirname "$0")/.."
set -a; . ci/versions.conf; set +a
DEST=android/app/build/rust-jniLibs/arm64-v8a
mkdir -p "$DEST" /tmp/mpv-aar
curl -sL -o /tmp/libmpv.aar "$MPV_AAR_URL"
echo "${MPV_AAR_SHA256}  /tmp/libmpv.aar" | sha256sum -c -
unzip -qo /tmp/libmpv.aar 'jni/arm64-v8a/*' -d /tmp/mpv-aar
for so in /tmp/mpv-aar/jni/arm64-v8a/*.so; do
  [ "$(basename "$so")" = "libplayer.so" ] && continue
  cp "$so" "$DEST/"
done
grep -qa mediacodec_embed "$DEST/libmpv.so" || { echo "::error::libmpv بلا mediacodec_embed"; exit 1; }
if readelf -d "$DEST/libmpv.so" | grep -q libplayer; then echo "::error::libmpv يعتمد libplayer"; exit 1; fi
ls -l "$DEST"
