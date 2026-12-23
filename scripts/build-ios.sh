#!/bin/sh
# Builds the Rust core for iPhone and the simulator, and generates the Swift code
# that calls it. Run this before xcodegen, and again after changing the core.
set -eu
cd "$(dirname "$0")/.."

# Xcode doesn't pass this on to outside build tools.
export IPHONEOS_DEPLOYMENT_TARGET=17.0
output=ios/Generated
targets="aarch64-apple-ios aarch64-apple-ios-sim"

# shellcheck disable=SC2086 # One argument per target.
rustup target add $targets
rm -rf "$output"
mkdir -p "$output/headers"
sh scripts/generate-bindings.sh swift "$output"
mv "$output/alembrei_coreFFI.h" "$output/headers/"
mv "$output/alembrei_coreFFI.modulemap" "$output/headers/module.modulemap"

for target in $targets; do
    cargo build --release --locked -p alembrei-core --target "$target"
done
xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/release/libalembrei_core.a -headers "$output/headers" \
    -library target/aarch64-apple-ios-sim/release/libalembrei_core.a -headers "$output/headers" \
    -output "$output/AlembreiCore.xcframework"
