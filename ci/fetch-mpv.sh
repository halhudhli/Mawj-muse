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
# مرايا Maven Central احتياطاً عند حد المعدل (429) على repo1.
MPV_PATH="${MPV_AAR_URL#https://repo1.maven.org/maven2/}"
ok=""
for base in "https://repo1.maven.org/maven2" "https://repo.maven.apache.org/maven2" "https://maven-central.storage-download.googleapis.com/maven2"; do
  if curl -fsSL --retry 3 --retry-delay 5 --retry-all-errors -o /tmp/libmpv.aar "$base/$MPV_PATH"; then ok=1; break; fi
  echo "::warning::فشل تنزيل mpv من $base، تُجرَّب مرآة أخرى"
done
[ -n "$ok" ] || { echo "::error::تعذّر تنزيل libmpv من كل مرايا Maven Central"; exit 1; }
echo "${MPV_AAR_SHA256}  /tmp/libmpv.aar" | sha256sum -c -
unzip -qo /tmp/libmpv.aar "jni/${ABI}/*" -d /tmp/mpv-aar
for so in /tmp/mpv-aar/jni/"${ABI}"/*.so; do
  [ "$(basename "$so")" = "libplayer.so" ] && continue
  cp "$so" "$DEST/"
done
grep -qa mediacodec_embed "$DEST/libmpv.so" || { echo "::error::libmpv بلا mediacodec_embed"; exit 1; }
if readelf -d "$DEST/libmpv.so" | grep -q libplayer; then echo "::error::libmpv يعتمد libplayer"; exit 1; fi
ls -l "$DEST"
