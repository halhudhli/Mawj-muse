#!/usr/bin/env bash
# بناء APK نسخة Rust: اختبارات Rust، مكتبة arm64، تغليف Gradle بـGroovy.
set -euo pipefail
trap 'echo "::error::فشل ci/android.sh عند السطر ${LINENO}: ${BASH_COMMAND}"' ERR
cd "$(dirname "$0")/.."
# shellcheck disable=SC1091
set -a; . ci/versions.conf; set +a
export MAWJ_BUILD_NUMBER="${GITHUB_RUN_NUMBER:-0}"

echo "::group::فحص الأسرار وKotlin"
python3 scripts/scan_secrets.py
if find . -name '*.kt' -o -name '*.kts' | grep -q .; then
  echo "::error::وُجد ملف Kotlin؛ ممنوع نهائياً في mawj-rust"
  find . -name '*.kt' -o -name '*.kts'
  exit 1
fi
echo "::endgroup::"

echo "::group::أدوات أندرويد"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
SDKMANAGER="$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager"
yes | "$SDKMANAGER" --licenses >/dev/null || true
"$SDKMANAGER" --sdk_root="$ANDROID_HOME" "platforms;android-${SDK_PLATFORM}" "platforms;android-35" "build-tools;${BUILD_TOOLS_VERSION}" "ndk;${NDK_VERSION}"
ls "$ANDROID_HOME/platforms"
export ANDROID_JAR="$ANDROID_HOME/platforms/android-${SDK_PLATFORM}/android.jar"
ls -l "$ANDROID_JAR"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/${NDK_VERSION}"
export ANDROID_NDK_ROOT="$ANDROID_NDK_HOME"
echo "::endgroup::"

echo "::group::Rust"
rustup toolchain install "${RUST_TOOLCHAIN}" --profile minimal
rustup default "${RUST_TOOLCHAIN}"
rustup target add aarch64-linux-android
if ! cargo test -p core-model -p core-store -p feat-player -p core-addons -p core-home -p core-details -p core-streams -p core-library -p core-progress -p core-search -p core-settings -p core-livetv -p core-party -p core-services -p core-net > /tmp/cargo-test.log 2>&1; then
  grep -E "^(error|test .* FAILED|failures:)" -A 6 /tmp/cargo-test.log | head -n 60 | while IFS= read -r line; do echo "::error::${line}"; done
  exit 1
fi
tail -n 5 /tmp/cargo-test.log
if ! command -v cargo-ndk >/dev/null; then
  cargo install cargo-ndk --version "${CARGO_NDK_VERSION}" --locked
fi
# cargo-ndk 4 يعمل داخل مجلد crate التطبيق.
if ! (cd crates/app && cargo ndk -t arm64-v8a --platform "${ANDROID_API}" \
  -o ../../android/app/build/rust-jniLibs build --release) > /tmp/cargo-ndk.log 2>&1; then
  { grep -E '^error' -A 8 /tmp/cargo-ndk.log | head -n 60; sed -n '/panicked/,$p' /tmp/cargo-ndk.log | head -n 20; } | while IFS= read -r line; do
    echo "::error::${line}"
  done
  exit 1
fi
tail -n 20 /tmp/cargo-ndk.log
bash ci/fetch-mpv.sh
ls -lh android/app/build/rust-jniLibs/arm64-v8a/
echo "::endgroup::"

echo "::group::Gradle"
if [ ! -x "$HOME/.gradle-dist/gradle-${GRADLE_VERSION}/bin/gradle" ]; then
  mkdir -p "$HOME/.gradle-dist"
  curl -fsSL "https://services.gradle.org/distributions/gradle-${GRADLE_VERSION}-bin.zip" \
    -o /tmp/gradle.zip
  unzip -q -o /tmp/gradle.zip -d "$HOME/.gradle-dist"
fi
GRADLE="$HOME/.gradle-dist/gradle-${GRADLE_VERSION}/bin/gradle"

# التوقيع الثابت دائماً: مفتاح واحد منشور base64 في المستودع
# (ci/signing/mawj-rust.keystore.b64) على نمط موج الحالي؛ لا بناء
# debug بتوقيع عابر أبداً، والغياب فشل صريح. المخاطرة موثقة في
# parity/build-ci.md.
KEYSTORE_B64="ci/signing/mawj-rust.keystore.b64"
if [ ! -s "$KEYSTORE_B64" ]; then
  echo "::error::مفتاح التوقيع الثابت غائب: $KEYSTORE_B64"
  exit 1
fi
base64 -d "$KEYSTORE_B64" > /tmp/mawj-rust.keystore
export MAWJRUST_KEYSTORE_PATH=/tmp/mawj-rust.keystore
export MAWJRUST_KEYSTORE_PASSWORD=${SIGNING_STORE_PASSWORD}
export MAWJRUST_KEY_ALIAS=${SIGNING_KEY_ALIAS}
export MAWJRUST_KEY_PASSWORD=${SIGNING_STORE_PASSWORD}
if ! "$GRADLE" :android:app:assembleRelease --no-daemon > /tmp/gradle.log 2>&1; then
  grep -E "^(e:|error:|FAILURE|\* What went wrong|Could not|Execution failed|> |Caused by)" -A 12 /tmp/gradle.log | head -n 80 | while IFS= read -r line; do echo "::error::${line}"; done
  tail -n 40 /tmp/gradle.log
  exit 1
fi
tail -n 20 /tmp/gradle.log
APK_SRC=$(find android/app/build/outputs/apk/release -name '*.apk' | head -1)
echo "SIGNED_WITH=fixed-keystore" >> "${GITHUB_ENV:-/dev/null}"
echo "::endgroup::"

mkdir -p dist
cp "$APK_SRC" dist/mawj-rust-arm64.apk
APKSIGNER="$ANDROID_HOME/build-tools/${BUILD_TOOLS_VERSION}/apksigner"
ZIPALIGN="$ANDROID_HOME/build-tools/${BUILD_TOOLS_VERSION}/zipalign"
"$APKSIGNER" verify --print-certs dist/mawj-rust-arm64.apk
"$ZIPALIGN" -c -P 16 4 dist/mawj-rust-arm64.apk
unzip -l dist/mawj-rust-arm64.apk | grep 'lib/arm64-v8a/'
ls -lh dist/mawj-rust-arm64.apk
sha256sum dist/mawj-rust-arm64.apk | tee dist/mawj-rust-arm64.apk.sha256
