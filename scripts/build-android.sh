#!/usr/bin/env bash
# Builds HYPER-PRAY for Android: the Rust core, then the APK around it.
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
export "CARGO_TARGET_${name}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384"

cd "$root"
cargo build --release --locked -p hp-android --target "$target"
libs="$root/android/app/src/main/jniLibs"
rm -rf "$libs"
mkdir -p "$libs/$abi"
cp "target/$target/release/libhyperpray.so" "$libs/$abi/"

version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
cd android
gradle --console=plain "assemble${kind^}" "lint${kind^}" "-PhpVersion=$version" "-PhpAbi=$abi"
ls -l "$root/android/app/build/outputs/apk/$kind"/*.apk
