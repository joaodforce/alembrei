# Alembrei

Free, open source reminders for iPhone and Android, with sections for medicine and house chores.
No account, no server, no payments.

**Status:** an early prototype that only tests whether alerts ring on time. Don't rely on it for
medicine.

## How it fits together

| Folder | What it holds |
| --- | --- |
| `core` | Rust. Decides what fires and when, and stores the data |
| `android` | Kotlin and Jetpack Compose. Hands the plan to Android and shows the screens |
| `ios` | Swift and SwiftUI. Does the same for iPhone |
| `i18n` | All app text, in English, Brazilian Portuguese and Latin American Spanish |
| `bindgen` | Generates the Swift and Kotlin code that calls Rust |

## Building

Install [Rust](https://rustup.rs) first. `rust-toolchain.toml` picks the version.

**Core:** `cargo test`

**Android:** install the Android SDK with NDK 28.2.13676358, then:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked
cd android && ./gradlew installDebug
```

**iPhone:** on a Mac with Xcode 26 and [XcodeGen](https://github.com/yonaskolb/XcodeGen):

```sh
scripts/build-ios.sh
cd ios && xcodegen && open Alembrei.xcodeproj
```

## The alert test

*Start the week-long test* adds six daily reminders, two of them critical. *Test results* then
counts the alerts that arrived, the ones not seen, and the longest delay.

On iPhone, an app can't tell a notification you cleared from one that never arrived. Open the app
before clearing them, or answer them with their buttons.

## License

[Mozilla Public License 2.0](LICENSE)
