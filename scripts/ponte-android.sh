#!/usr/bin/env bash
# Compila o motor para o celular (arm64) e deixa a biblioteca onde o Gradle procura.
# Precisa do ANDROID_HOME com o NDK e do alvo: rustup target add aarch64-linux-android
set -euo pipefail
cd "$(dirname "$0")/.."
ndk=$(ls -d "${ANDROID_HOME:?defina ANDROID_HOME}"/ndk/* | sort -V | tail -1)
bin=$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin)
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android31-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export CXX_aarch64_linux_android="$bin/aarch64-linux-android31-clang++"
export AR_aarch64_linux_android="$bin/llvm-ar"
# páginas de 16 KB, que os aparelhos novos exigem
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"
cargo build --release --target aarch64-linux-android -p ponte
mkdir -p android/app/src/main/jniLibs/arm64-v8a
cp target/aarch64-linux-android/release/libponte.so android/app/src/main/jniLibs/arm64-v8a/
