# Libretita desktop app

Plug in a VivaChek Ino and its readings are copied on their own. The history is an encrypted SQLite file, and its key is in the system keychain. Rust reads the meter and stores the data; React only draws the screens. Early version, not published yet.

You need Rust, Node.js 22 and pnpm. On Linux, also the [Tauri system packages](https://tauri.app/start/prerequisites/) and `libudev-dev`.

```bash
cd app
pnpm install
pnpm app                                # the app, with live reload
pnpm dev                                # only the screens, in a browser, with invented data
pnpm tauri build --bundles app          # Libretita.app, on a Mac
cd src-tauri && cargo test              # reader and storage, with synthetic data
```

To compare with a real meter without showing any reading, save a file with `libretita import -o FILE` and run `LIBRETITA_CSV=FILE cargo test -- --ignored --nocapture`. Delete the file afterwards.

**Losing the keychain entry means losing access to the history.** There is no recovery code yet (#12), so export a copy from time to time. The exported file is not encrypted.
