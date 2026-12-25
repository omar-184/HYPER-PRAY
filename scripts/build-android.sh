#!/usr/bin/env bash
# Builds HYPER-PRAY for Android: the Rust app, then the APK around it.
# HP_ABI=x86_64 builds for the emulator; HP_BUILD=debug makes the kind whose
# files a test may read.
#
# Needs: the Android SDK (ANDROID_HOME) with platform 36, build tools and an
# NDK, JDK 17 or newer, Gradle 8.13 or newer, and Rust's target for the ABI.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
abi="${HP_ABI:-arm64-v8a}"
kind="${HP_BUILD:-release}"
case "$abi" in
  arm64-v8a) target=aarch64-linux-android ;;
  x86_64) target=x86_64-linux-android ;;
  *) echo "HP_ABI must be arm64-v8a or x86_64" >&2; exit 1 ;;
esac
ndk="$(ls -d "${ANDROID_HOME:?set ANDROID_HOME}"/ndk/* | sort -V | tail -1)"
bin="$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin | head -1)"
name="$(echo "$target" | tr 'a-z-' 'A-Z_')"
export "CARGO_TARGET_${name}_LINKER=$bin/${target}29-clang"
# Android 15 phones may use 16 KB memory pages.
# Slint draws with Skia, which is C++: its runtime is linked and shipped.
export "CARGO_TARGET_${name}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384 -C link-arg=-lc++_shared"
export "CC_${target//-/_}=$bin/${target}29-clang" "CXX_${target//-/_}=$bin/${target}29-clang++" "AR_${target//-/_}=$bin/llvm-ar"
export CXXSTDLIB=c++_shared ANDROID_NDK_HOME="$ndk" ANDROID_NDK_ROOT="$ndk"
ANDROID_JAR="$(ls -d "$ANDROID_HOME"/platforms/android-*/android.jar | sort -V | tail -1)"
export ANDROID_JAR

cd "$root"
cargo build --release --locked -p hp-android --target "$target"
libs="$root/android/app/src/main/jniLibs"
rm -rf "$libs"
mkdir -p "$libs/$abi"
cp "target/$target/release/libhyperpray.so" "$libs/$abi/"
cp "$(dirname "$bin")/sysroot/usr/lib/$target/libc++_shared.so" "$libs/$abi/"
# Every C++ part the app needs must be in the runtime that ships with it:
# otherwise it stops as it opens.
missing="$(comm -23 \
  <("$bin/llvm-nm" -D --undefined-only "$libs/$abi/libhyperpray.so" | awk '{print $2}' | grep __ndk1 | sort -u) \
  <("$bin/llvm-nm" -D --defined-only "$libs/$abi/libc++_shared.so" | awk '{print $3}' | sort -u))"
[ -z "$missing" ] || { echo "missing from the C++ runtime: $missing" >&2; exit 1; }

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
cd android
gradle --console=plain "assemble${kind^}" "lint${kind^}" "-PhpVersion=$version" "-PhpAbi=$abi"
ls -l "$root/android/app/build/outputs/apk/$kind"/*.apk
