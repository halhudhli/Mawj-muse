#!/usr/bin/env bash
# بوابة مكتبة mpv: تنزيل AAR مثبّت البصمة، أخذ .so للمعمارية
# المطلوبة فقط دون غلاف Kotlin. الافتراضي arm64-v8a للمنشور؛
# بوابة المحاكي تمرر x86_64 للفحص الداخلي فقط.
set -euo pipefail
cd "$(dirname "$0")/.."
set -a; . ci/versions.conf; set +a
ABI="${MAWJ_MPV_ABI:-arm64-v8a}"
JNILIBS_DIR="${MAWJ_JNILIBS_DIR:-build/rust-jniLibs}"
DEST="android/app/${JNILIBS_DIR}/${ABI}"
mkdir -p "$DEST" /tmp/mpv-aar
curl -fsSL --retry 5 --retry-delay 5 --retry-all-errors -o /tmp/libmpv.aar "$MPV_AAR_URL"
echo "${MPV_AAR_SHA256}  /tmp/libmpv.aar" | sha256sum -c -
unzip -qo /tmp/libmpv.aar "jni/${ABI}/*" -d /tmp/mpv-aar
for so in /tmp/mpv-aar/jni/"${ABI}"/*.so; do
  [ "$(basename "$so")" = "libplayer.so" ] && continue
  cp "$so" "$DEST/"
done
grep -qa mediacodec_embed "$DEST/libmpv.so" || { echo "::error::libmpv بلا mediacodec_embed"; exit 1; }
if readelf -d "$DEST/libmpv.so" | grep -q libplayer; then echo "::error::libmpv يعتمد libplayer"; exit 1; fi
ls -l "$DEST"
