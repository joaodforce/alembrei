#!/bin/sh
# Usage: generate-bindings.sh kotlin|swift OUTPUT_DIRECTORY
# Generates the code that lets an app call the Rust core.
set -eu
language=$1
output=$2
cd "$(dirname "$0")/.."

cargo build --locked -p alembrei-core
case "$(uname -s)" in
    Darwin) library=target/debug/libalembrei_core.dylib ;;
    *) library=target/debug/libalembrei_core.so ;;
esac
cargo run --quiet --locked -p alembrei-bindgen -- \
    generate "$library" --language "$language" --out-dir "$output" --no-format
