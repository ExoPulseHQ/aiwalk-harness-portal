# aIwalk Harness Portal: install, build and layout

Called "aIwalk System Setup" until 0.3.64. The repository, the program (`aiwalk-setup`) and the app id
(`com.aiwalk.setup`) keep their names, so installed copies update in place and stay signed in.

The app every team member installs first: sign in with GitHub, see what you can open, download the team's documents,
and reach the lab machines through Cloudflare. It needs no gh and no cloudflared: it signs in, keeps the sign-in and carries SSH itself. On Windows git comes with it.

## Install

[Releases](https://github.com/ExoPulseHQ/aiwalk-system-setup-portal/releases/latest), then the file for your computer:

| Computer | File |
|---|---|
| Windows | `..._x64-setup.exe` (or the `.msi`) |
| Mac with Apple silicon (M1 and later) | `..._aarch64.dmg` |
| Mac with Intel | `..._x64.dmg` |
| Ubuntu / Debian | `..._amd64.deb` (`sudo apt install ./<file>.deb`) |
| Other Linux | `..._amd64.AppImage` |

The `.app.tar.gz` files are for updates; you do not need them. The app is not signed with a paid certificate yet:
Windows SmartScreen asks once (*More info*, *Run anyway*); on macOS open it once, then System Settings, Privacy &
Security, *Open Anyway*.

Who can download: members of ExoPulseHQ (the `members` team writes here). Interns are outside collaborators, so an
owner gives each one **read** on this repository along with `exo-book` and `exo-papers`.

## Contribute

Members open a branch and a pull request; an owner merges. Releases ship to everyone's computer, so only a tag pushed
by an owner builds one (`.github/workflows/release.yml`): `git tag -a v0.2.0 -m ... && git push origin v0.2.0`.

`hosts/` holds scripts owners run **with sudo** on lab machines (`install-host.sh`, `lockdown.sh`). Before running
one, check who changed it last: `git log -p hosts/`.

## Layout

- `desktop/`: the Tauri app (Rust in `src/`, the page in `ui/`); `fetch-tools.sh` puts MinGit into `desktop/tools/` for Windows
  before bundling, checksum verified.
- `core/`: logic with tests, no UI (`cargo test -p exo-core`).
- `hosts/`: what runs on the lab machines: status page, VNC desktops, first setup, lockdown.
- `aiwalk-setup`, `android/`, `windows/`, `lib/`: the earlier Python app and its phone and VM parts.

## Android build (first version)

The phone app is the same crate built as a library: `desktop/src/app.rs` holds the app, `main.rs` (computers) and
`lib.rs` (Android, `run()`) both include it. It signs in with GitHub and Cloudflare, shows the Machines page (status,
hardware numbers, who can connect, the ssh command to copy) and the owners' HTTPS tools. It downloads the vault into
`Documents/aIwalk/<repo>` (shared storage, so Obsidian for Android can open it; Android asks for "All files access"
first) and brings it up to date with libgit2 inside the app (`desktop/src/phonegit.rs`): no commit or push, and the
on-demand folders (papers) are left for later. No terminals, desktops or updates. The Android project is `desktop/gen/android` (made by
`cargo tauri android init`, then edited: backups off, the app's icon, the storage permission). Sign-ins are files in the app's private folder (see `secrets.rs`).

One-time setup (Android SDK command-line tools, platform 36/37, build-tools 36, NDK 29, JDK 21, tauri-cli 2.12):

```
export ANDROID_HOME=/media/eddlai/DATA/android-sdk
export NDK_HOME=$ANDROID_HOME/ndk/29.0.14206865
export JAVA_HOME=/media/eddlai/DATA/jdk/jdk-21.0.12.1+1
export CARGO_TARGET_DIR=/media/eddlai/DATA/tmp-target-android
export PATH=$ANDROID_HOME/cargo-tools/bin:$ANDROID_HOME/platform-tools:$JAVA_HOME/bin:$PATH
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cargo install tauri-cli --version "^2" --locked --root $ANDROID_HOME/cargo-tools
```

Build a debug APK (64-bit ARM phones) from `desktop/`, with `desktop/tools/` present (`mkdir -p desktop/tools`):

```
cargo tauri android build --debug --apk --target aarch64
# desktop/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
adb install -r <that file>
```

A test build that installs beside the released app (which is signed with the team's key): set
`AIWALK_APP_ID_SUFFIX=.dev` for the build, which makes the id `com.aiwalk.setup.dev`; sign it with any key you own.
The phone's git has its own test on a computer (needs the network, uses public GitHub repos):
`cargo test -p aiwalk-setup --features phone-git phonegit`.

The browser preview shows the phone page with `?os=android`; it refuses every command the phone build does not have.

## Licence

Copyright (C) 2026 aIwalk Co., Ltd. (智意行科技股份有限公司, 統一編號 60331893)

The copyright in what eddLai wrote was assigned to aIwalk Co., Ltd. by an agreement signed on 2026-12-02; what eddLai
adds after that day is assigned as it is made. Other contributors keep the copyright in what they contributed and
license it to the company under `CONTRIBUTING.md`.

This program is free software: you can redistribute it and/or modify it under the terms of the GNU Affero General
Public License, version 3, as published by the Free Software Foundation. It is distributed in the hope that it will be
useful, but without any warranty; see `LICENSE` for the full text.

A use the AGPL does not allow (keeping changes closed, or building it into a closed product or service) needs a
commercial licence from aIwalk Co., Ltd.; write to info@aiwalkcorp.com. A commercial licence covers the company's own
code only: the components of others inside the builds stay under their own licences, and those under the AGPL, the
GPL, the LGPL or the MPL (the security-key firmware, MinGit, libgit2 and a few Rust libraries among them) are never
part of it. Contributions are accepted under the agreement in `CONTRIBUTING.md`.

The same statement, with the components of others and where their source is, is the file `NOTICE`; the Rust libraries
and the text of each of their licences are in `THIRD_PARTY_LICENSES` (written by `python3 desktop/third_party.py`,
to run again whenever `Cargo.lock` changes). The app shows all three from the copyright line at the foot of its
sidebar, and `aiwalk-setup --license [text|others|all]` prints them.

Parts that come from other projects keep their own licences, and a commercial licence from aIwalk Co., Ltd. does not
cover them:

- `desktop/firmware/`: the security-key firmware image built into the app is pico-fido with a small patch, both
  AGPL-3.0. Its source and build steps are in that folder.
- MinGit, which the Windows installer carries (`desktop/fetch-tools.sh`): GPL-2.0, from git-for-windows.
- The MPL-2.0 crates Tauri brings in (cssparser, cssparser-macros, dtoa-short, selectors, option-ext), and
  `lib/fido2/public_suffix_list.dat`.
- Everything else under `lib/`, the fonts in `desktop/ui/fonts/`, the icons in `desktop/ui/icons.js` and the crates in
  `Cargo.lock`: permissive licences, named in their own files.
