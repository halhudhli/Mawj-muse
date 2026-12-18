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
  sed -n '/What went wrong/,/^\* Try/p' /tmp/gradle.log | head -n 40 | while IFS= read -r line; do echo "::error::${line}"; done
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
# مكتبة Rust يجب أن تعتمد libc++_shared في DT_NEEDED وإلا فشل
# dlopen عند الإقلاع (بوابة المحاكي، تشغيل 127).
rm -rf /tmp/apk-check && mkdir -p /tmp/apk-check
unzip -qo dist/mawj-rust-arm64.apk 'lib/arm64-v8a/libmawj_rust_app.so' -d /tmp/apk-check
if ! readelf -d /tmp/apk-check/lib/arm64-v8a/libmawj_rust_app.so | grep -q 'libc++_shared'; then
  echo "::error::libmawj_rust_app.so بلا اعتماد libc++_shared في DT_NEEDED"
  exit 1
fi

# فحوص ثابتة بعد بناء APK: وجود المكتبات الأصلية، محاذاة ELF
# ‏≥0x4000 (صفحات 16K) لكل .so، رموز الإقلاع والجسر في مكتبة
# Rust، وlib_name في المانيفست عبر aapt2. الفحص بـpython3
# (لا awk؛ strtonum غير متوفر في mawk).
echo "::group::فحوص APK الثابتة"
AAPT2="$ANDROID_HOME/build-tools/${BUILD_TOOLS_VERSION}/aapt2" \
python3 - dist/mawj-rust-arm64.apk <<'PYEOF'
import os
import struct
import subprocess
import sys
import zipfile

apk = sys.argv[1]
errors = []

with zipfile.ZipFile(apk) as zf:
    libs = {name.rsplit("/", 1)[-1]: name for name in zf.namelist()
            if name.startswith("lib/arm64-v8a/") and name.endswith(".so")}
    if not libs:
        errors.append("لا مكتبات .so تحت lib/arm64-v8a في APK")
    for required in ("libmawj_rust_app", "libmpv", "libavcodec",
                     "libavformat", "libavutil"):
        if not any(base.startswith(required + ".so") for base in libs):
            errors.append(f"مكتبة مفقودة في APK: {required}.so")

    def check_alignment(base, data):
        # ELF64: e_phoff@32, e_phentsize@54, e_phnum@56.
        if len(data) < 64 or data[:4] != b"\x7fELF" or data[4] != 2:
            errors.append(f"{base}: ليس ELF64 صالحاً")
            return
        phoff = struct.unpack_from("<Q", data, 32)[0]
        phentsize, phnum = struct.unpack_from("<HH", data, 54)
        for i in range(phnum):
            off = phoff + i * phentsize
            if off + 56 > len(data):
                errors.append(f"{base}: ترويسة برنامج مقطوعة")
                return
            p_type = struct.unpack_from("<I", data, off)[0]
            p_align = struct.unpack_from("<Q", data, off + 48)[0]
            if p_type == 1 and p_align < 0x4000:  # PT_LOAD
                errors.append(
                    f"{base}: محاذاة PT_LOAD ‏{p_align:#x} أقل من 0x4000")

    def dynsym_names(data):
        # ELF64 section headers: e_shoff@40, e_shentsize@58,
        # e_shnum@60; SHT_DYNSYM=11، sh_link@40، sh_offset@24،
        # sh_size@32، sh_entsize@56.
        names = set()
        if len(data) < 64 or data[:4] != b"\x7fELF" or data[4] != 2:
            return names
        shoff = struct.unpack_from("<Q", data, 40)[0]
        shentsize, shnum = struct.unpack_from("<HH", data, 58)
        sections = []
        for i in range(shnum):
            off = shoff + i * shentsize
            if off + 64 > len(data):
                return names
            sh_type = struct.unpack_from("<I", data, off + 4)[0]
            sh_offset, sh_size = struct.unpack_from("<QQ", data, off + 24)
            sh_link = struct.unpack_from("<I", data, off + 40)[0]
            sh_entsize = struct.unpack_from("<Q", data, off + 56)[0]
            sections.append((sh_type, sh_offset, sh_size, sh_link, sh_entsize))
        for sh_type, sh_offset, sh_size, sh_link, sh_entsize in sections:
            if sh_type != 11 or sh_entsize == 0 or sh_link >= len(sections):
                continue
            _, str_off, str_size, _, _ = sections[sh_link]
            strtab = data[str_off:str_off + str_size]
            for j in range(sh_offset, sh_offset + sh_size, sh_entsize):
                if j + 4 > len(data):
                    break
                name_off = struct.unpack_from("<I", data, j)[0]
                if name_off < len(strtab):
                    end = strtab.find(b"\0", name_off)
                    if end > name_off:
                        names.add(strtab[name_off:end].decode("utf-8", "replace"))
        return names

    app_data = None
    for base, entry in sorted(libs.items()):
        data = zf.read(entry)
        check_alignment(base, data)
        if base.startswith("libmawj_rust_app.so"):
            app_data = data

    if app_data is not None:
        symbols = dynsym_names(app_data)
        required_symbols = (
            "android_main",
            "ANativeActivity_onCreate",
            "Java_com_luxo_stream_rust_PlayerBridge_nativeAttach",
            "Java_com_luxo_stream_rust_PlayerBridge_nativeInit",
            "Java_com_luxo_stream_rust_PlayerBridge_nativeSurfaceCreated",
            "Java_com_luxo_stream_rust_PlayerBridge_nativeSurfaceDestroyed",
            "Java_com_luxo_stream_rust_PlayerBridge_nativeDestroy",
            "Java_com_luxo_stream_rust_ExoBridge_nativeOnExoError",
        )
        for symbol in required_symbols:
            if symbol not in symbols and symbol.encode() not in app_data:
                errors.append(f"رمز مفقود في libmawj_rust_app.so: {symbol}")

# lib_name في المانيفست المترجم عبر aapt2.
aapt2 = os.environ.get("AAPT2", "")
try:
    xmltree = subprocess.run(
        [aapt2, "dump", "xmltree", apk, "--file", "AndroidManifest.xml"],
        capture_output=True, text=True, timeout=120)
    out = xmltree.stdout + xmltree.stderr
    if "android.app.lib_name" not in out or "mawj_rust_app" not in out:
        errors.append("android.app.lib_name=mawj_rust_app غير موجود في المانيفست")
except (OSError, subprocess.TimeoutExpired) as exc:
    errors.append(f"تعذّر تشغيل aapt2 لفحص المانيفست: {exc}")

if errors:
    for error in errors:
        print(f"::error::{error}")
    sys.exit(1)
print("فحوص APK الثابتة: مكتبات ومحاذاة ورموز وlib_name سليمة")
PYEOF
echo "::endgroup::"

ls -lh dist/mawj-rust-arm64.apk
sha256sum dist/mawj-rust-arm64.apk | tee dist/mawj-rust-arm64.apk.sha256
