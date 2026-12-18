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
curl -sL -o /tmp/libmpv.aar "$MPV_AAR_URL"
echo "${MPV_AAR_SHA256}  /tmp/libmpv.aar" | sha256sum -c -
unzip -qo /tmp/libmpv.aar "jni/${ABI}/*" -d /tmp/mpv-aar
for so in /tmp/mpv-aar/jni/"${ABI}"/*.so; do
  # libc++_shared من AAR قديمة (x86_64 منها بلا
  # std::__ndk1::__hash_memory)؛ نأخذ نسخة NDK المطابقة لبناء
  # Rust أدناه بدلها.
  case "$(basename "$so")" in
    libplayer.so|libc++_shared.so) continue ;;
  esac
  cp "$so" "$DEST/"
done
case "$ABI" in
  arm64-v8a) TRIPLE=aarch64-linux-android ;;
  x86_64) TRIPLE=x86_64-linux-android ;;
  *) echo "::error::معمارية غير مدعومة: $ABI"; exit 1 ;;
esac
NDK_LIBCXX="${ANDROID_NDK_HOME:?ANDROID_NDK_HOME غير مضبوط}/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/${TRIPLE}/libc++_shared.so"
if [ ! -f "$NDK_LIBCXX" ]; then
  echo "::error::libc++_shared من NDK غير موجودة: $NDK_LIBCXX"
  exit 1
fi
cp "$NDK_LIBCXX" "$DEST/libc++_shared.so"
grep -qa __hash_memory "$DEST/libc++_shared.so" || {
  echo "::error::libc++_shared بلا __hash_memory"; exit 1; }
grep -qa mediacodec_embed "$DEST/libmpv.so" || { echo "::error::libmpv بلا mediacodec_embed"; exit 1; }
if readelf -d "$DEST/libmpv.so" | grep -q libplayer; then echo "::error::libmpv يعتمد libplayer"; exit 1; fi
ls -l "$DEST"
