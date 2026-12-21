#!/usr/bin/env bash
# بوابة إقلاع داخلية: بناء نسخة x86_64 للفحص فقط (لا تُنشر ولا
# تغيّر APK arm64 المنشور)، تثبيتها على محاكي أندرويد، تشغيل
# النشاط الرئيسي، وانتظار وصول أول شاشة. النجاح يعني: العملية
# حية، وboot-stage.txt وصل إلى run، ولا FATAL في logcat.
# لقطة الشاشة وسجل الإقلاع يُحفظان في dist-test/ دليلاً.
# المحاكي دليل داخلي فقط؛ لا يثبت عمل التطبيق على جهاز المستخدم.
set -euo pipefail
trap 'echo "::error::فشل ci/emulator-gate.sh عند السطر ${LINENO}: ${BASH_COMMAND}"' ERR
cd "$(dirname "$0")/.."
# shellcheck disable=SC1091
set -a; . ci/versions.conf; set +a
export MAWJ_BUILD_NUMBER="${GITHUB_RUN_NUMBER:-0}"
PKG="com.luxo.stream.rust"
EMU_API=35
mkdir -p dist-test

echo "::group::أدوات أندرويد والمحاكي"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
SDKMANAGER="$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager"
AVDMANAGER="$ANDROID_HOME/cmdline-tools/latest/bin/avdmanager"
ADB="$ANDROID_HOME/platform-tools/adb"
EMULATOR="$ANDROID_HOME/emulator/emulator"
yes | "$SDKMANAGER" --licenses >/dev/null || true
echo "sdkmanager start $(date -u +%H:%M:%S)"
timeout 900 "$SDKMANAGER" --sdk_root="$ANDROID_HOME" \
  "platforms;android-${SDK_PLATFORM}" "build-tools;${BUILD_TOOLS_VERSION}" \
  "ndk;${NDK_VERSION}" "platform-tools" "emulator" \
  "system-images;android-${EMU_API};google_apis;x86_64"
export ANDROID_JAR="$ANDROID_HOME/platforms/android-${SDK_PLATFORM}/android.jar"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/${NDK_VERSION}"
export ANDROID_NDK_ROOT="$ANDROID_NDK_HOME"
echo "sdkmanager done $(date -u +%H:%M:%S)"
echo "::endgroup::"

echo "::group::بناء نسخة x86_64 للفحص الداخلي"
rustup target add x86_64-linux-android
if ! command -v cargo-ndk >/dev/null; then
  cargo install cargo-ndk --version "${CARGO_NDK_VERSION}" --locked
fi
rm -rf android/app/build/rust-jniLibs-x86
echo "cargo x86_64 start $(date -u +%H:%M:%S)"
if ! (cd crates/app && timeout 1200 cargo ndk -t x86_64 --platform "${ANDROID_API}" \
  -o ../../android/app/build/rust-jniLibs-x86 build --release) \
  > /tmp/cargo-ndk-x86.log 2>&1; then
  { grep -E '^error' -A 8 /tmp/cargo-ndk-x86.log | head -n 60
    sed -n '/panicked/,$p' /tmp/cargo-ndk-x86.log | head -n 20
  } | while IFS= read -r line; do echo "::error::${line}"; done
  exit 1
fi
tail -n 5 /tmp/cargo-ndk-x86.log
echo "cargo x86_64 done $(date -u +%H:%M:%S)"
MAWJ_MPV_ABI=x86_64 MAWJ_JNILIBS_DIR=build/rust-jniLibs-x86 \
  bash ci/fetch-mpv.sh
ls -lh android/app/build/rust-jniLibs-x86/x86_64/

if [ ! -x "$HOME/.gradle-dist/gradle-${GRADLE_VERSION}/bin/gradle" ]; then
  mkdir -p "$HOME/.gradle-dist"
  curl -fsSL "https://services.gradle.org/distributions/gradle-${GRADLE_VERSION}-bin.zip" \
    -o /tmp/gradle.zip
  unzip -q -o /tmp/gradle.zip -d "$HOME/.gradle-dist"
fi
GRADLE="$HOME/.gradle-dist/gradle-${GRADLE_VERSION}/bin/gradle"
# التوقيع من GitHub Secrets فقط (قرار 2026-12-18).
if [ -z "${MAWJ_RUST_KEYSTORE_B64:-}" ] || [ -z "${MAWJ_RUST_KEYSTORE_PASSWORD:-}" ] || [ -z "${MAWJ_RUST_KEY_ALIAS:-}" ]; then
  echo "::error::أسرار توقيع GitHub غائبة (MAWJ_RUST_KEYSTORE_*)"
  exit 1
fi
printf '%s' "$MAWJ_RUST_KEYSTORE_B64" | base64 -d > /tmp/mawj-rust.keystore
export MAWJRUST_KEYSTORE_PATH=/tmp/mawj-rust.keystore
export MAWJRUST_KEYSTORE_PASSWORD="$MAWJ_RUST_KEYSTORE_PASSWORD"
export MAWJRUST_KEY_ALIAS="$MAWJ_RUST_KEY_ALIAS"
export MAWJRUST_KEY_PASSWORD="$MAWJ_RUST_KEYSTORE_PASSWORD"
export MAWJ_ABI_FILTER=x86_64
export MAWJ_JNILIBS_DIR=build/rust-jniLibs-x86
rm -rf android/app/build/outputs/apk/release
echo "gradle x86_64 start $(date -u +%H:%M:%S)"
if ! timeout 900 "$GRADLE" :android:app:assembleRelease --no-daemon \
  > /tmp/gradle-x86.log 2>&1; then
  sed -n '/What went wrong/,/^\* Try/p' /tmp/gradle-x86.log | head -n 40 \
    | while IFS= read -r line; do echo "::error::${line}"; done
  tail -n 40 /tmp/gradle-x86.log
  exit 1
fi
APK_SRC=$(find android/app/build/outputs/apk/release -name '*.apk' | head -1)
cp "$APK_SRC" dist-test/mawj-rust-x86_64-test.apk
unzip -l dist-test/mawj-rust-x86_64-test.apk | grep 'lib/x86_64/'
ls -lh dist-test/mawj-rust-x86_64-test.apk
echo "::endgroup::"

echo "::group::إقلاع المحاكي"
export ANDROID_AVD_HOME="$HOME/.android/avd"
mkdir -p "$ANDROID_AVD_HOME"
rm -rf "$ANDROID_AVD_HOME/mawj-gate.avd" "$ANDROID_AVD_HOME/mawj-gate.ini"
echo no | "$AVDMANAGER" create avd -n mawj-gate --force \
  -k "system-images;android-${EMU_API};google_apis;x86_64" \
  -d pixel_6 > /tmp/avdmanager.log 2>&1 || true
cat /tmp/avdmanager.log
# مقاس تابلت أفقي 1280×800 كما في مرجع التصميم، للقطة المقارنة.
# الكثافة 160 (لا 240): إن تبع Slint كثافة الشاشة فعامل القياس
# = الكثافة/160، فبكثافة 240 يصير المنطقي 853×533 ولا تقارن
# اللقطة بمرجع 1280×800؛ بكثافة 160 المنطقي 1280×800 في الحالين.
# المقاس الفعلي يُسجَّل في perf.txt عند أول إطار ويُطبع أدناه.
AVD_CFG="$ANDROID_AVD_HOME/mawj-gate.avd/config.ini"
if [ -f "$AVD_CFG" ]; then
  sed -i '/^hw.lcd.width=/d;/^hw.lcd.height=/d;/^hw.lcd.density=/d;/^hw.initialOrientation=/d' "$AVD_CFG"
  printf 'hw.lcd.width=1280\nhw.lcd.height=800\nhw.lcd.density=160\nhw.initialOrientation=landscape\n' >> "$AVD_CFG"
fi
if [ ! -f "$ANDROID_AVD_HOME/mawj-gate.ini" ]; then
  echo "::error::avdmanager لم ينشئ mawj-gate.ini"
  tail -n 30 /tmp/avdmanager.log | while IFS= read -r line; do
    echo "::error::avd: ${line}"
  done
  find "$HOME" "$ANDROID_HOME" -name 'mawj-gate.ini' 2>/dev/null \
    | while IFS= read -r line; do echo "::error::found: ${line}"; done || true
  ls -la "$ANDROID_AVD_HOME" || true
  exit 1
fi
echo "emulator start $(date -u +%H:%M:%S)"
"$EMULATOR" -avd mawj-gate -no-window -no-audio -no-boot-anim \
  -gpu swiftshader_indirect -no-snapshot -wipe-data \
  -memory 4096 -cores 4 \
  -netdelay none -netspeed full > /tmp/emulator.log 2>&1 &
EMU_PID=$!
cleanup() {
  "$ADB" emu kill >/dev/null 2>&1 || true
  kill "$EMU_PID" >/dev/null 2>&1 || true
}
trap cleanup EXIT
sleep 10
if ! kill -0 "$EMU_PID" 2>/dev/null; then
  echo "::error::المحاكي مات فور بدئه"
  tail -n 40 /tmp/emulator.log | while IFS= read -r line; do
    echo "::error::emu: ${line}"
  done
  exit 1
fi
if ! timeout 180 "$ADB" wait-for-device; then
  echo "::error::adb لم ير المحاكي خلال 180 ثانية"
  tail -n 40 /tmp/emulator.log | while IFS= read -r line; do
    echo "::error::emu: ${line}"
  done
  exit 1
fi
echo "adb sees device $(date -u +%H:%M:%S)"
BOOTED=""
for _ in $(seq 1 60); do
  if [ "$("$ADB" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = "1" ]; then
    BOOTED=1
    break
  fi
  if ! kill -0 "$EMU_PID" 2>/dev/null; then
    echo "::error::المحاكي مات قبل الإقلاع"
    tail -n 40 /tmp/emulator.log | while IFS= read -r line; do
      echo "::error::${line}"
    done
    exit 1
  fi
  sleep 5
done
if [ -z "$BOOTED" ]; then
  echo "::error::المحاكي لم يكمل الإقلاع خلال المهلة"
  tail -n 40 /tmp/emulator.log | while IFS= read -r line; do
    echo "::error::emu: ${line}"
  done
  exit 1
fi
echo "المحاكي أقلع"
echo "::endgroup::"

echo "::group::تثبيت وتشغيل وانتظار أول شاشة"
"$ADB" root >/dev/null 2>&1 || true
"$ADB" wait-for-device
"$ADB" install -r dist-test/mawj-rust-x86_64-test.apk
"$ADB" logcat -c
"$ADB" shell am start -W -n "${PKG}/.MainActivity" \
  | tee dist-test/emulator-start.txt
STAGE=""
ALIVE=""
for _ in $(seq 1 18); do
  sleep 5
  STAGE=$("$ADB" shell "cat /data/data/${PKG}/files/boot-stage.txt" \
    2>/dev/null | tr -d '\r' || true)
  ALIVE=$("$ADB" shell pidof "$PKG" 2>/dev/null | tr -d '\r' || true)
  echo "boot-stage=${STAGE:-?} pid=${ALIVE:-none}"
  if [ "$STAGE" = "run" ] && [ -n "$ALIVE" ]; then
    break
  fi
  if [ -z "$ALIVE" ] && [ -n "$STAGE" ]; then
    break
  fi
done
# ثبات بعد الوصول: العملية تبقى حية ولا تنهار بعد أول إطار.
sleep 10
ALIVE=$("$ADB" shell pidof "$PKG" 2>/dev/null | tr -d '\r' || true)
STAGE=$("$ADB" shell "cat /data/data/${PKG}/files/boot-stage.txt" \
  2>/dev/null | tr -d '\r' || true)
echo "$STAGE" > dist-test/emulator-boot-stage.txt
"$ADB" shell "cat /data/data/${PKG}/files/panic.txt" \
  > dist-test/emulator-panic.txt 2>/dev/null || true
"$ADB" exec-out screencap -p > dist-test/emulator-first-screen.png || true
"$ADB" shell "cat /data/data/${PKG}/files/perf.txt" \
  > dist-test/emulator-perf.txt 2>/dev/null || true
grep "مقاس النافذة" dist-test/emulator-perf.txt || echo "perf: لا سطر مقاس نافذة بعد"
"$ADB" logcat -d > dist-test/emulator-logcat.txt || true
"$ADB" shell dumpsys activity activities 2>/dev/null \
  | grep -E "topResumedActivity|ResumedActivity" | head -5 \
  | tee dist-test/emulator-top-activity.txt || true
ls -lh dist-test/
echo "::endgroup::"

FAIL=""
if [ "$STAGE" != "run" ]; then
  FAIL="لم يصل الإقلاع إلى run (المرحلة: ${STAGE:-غير معروفة})"
fi
if [ -z "$ALIVE" ]; then
  FAIL="${FAIL:+$FAIL؛ }العملية ماتت بعد التشغيل"
fi
if grep -q "FATAL EXCEPTION" dist-test/emulator-logcat.txt; then
  FAIL="${FAIL:+$FAIL؛ }FATAL EXCEPTION في logcat"
fi
if [ -s dist-test/emulator-panic.txt ]; then
  FAIL="${FAIL:+$FAIL؛ }وُجد panic.txt"
fi
if [ -n "$FAIL" ]; then
  echo "::error::بوابة الإقلاع فشلت: ${FAIL}"
  grep -E "FATAL|AndroidRuntime|panicked|boot-stage|تعذّر" \
    dist-test/emulator-logcat.txt | head -n 40 \
    | while IFS= read -r line; do echo "::error::${line}"; done || true
  if [ -s dist-test/emulator-panic.txt ]; then
    head -n 20 dist-test/emulator-panic.txt \
      | while IFS= read -r line; do echo "::error::panic: ${line}"; done
  fi
  exit 1
fi
echo "بوابة الإقلاع نجحت: أول شاشة وصلت (boot-stage=run)، العملية حية (pid=${ALIVE})، لا FATAL."
