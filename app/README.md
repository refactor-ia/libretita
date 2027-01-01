# Libretita desktop app

Plug in a VivaChek Ino and its readings are copied on their own. The history is an encrypted SQLite file, and its key is in the system keychain. Rust reads the meter and stores the data; React only draws the screens. Early version, not published yet.

You need Rust, Node.js 22 and pnpm. On Linux, also the [Tauri system packages](https://tauri.app/start/prerequisites/) and `libudev-dev`.

```bash
cd app
pnpm install
pnpm app                                # the app, with live reload
pnpm dev                                # only the screens, in a browser, with invented data
pnpm tauri build --bundles app          # Libretita.app, on a Mac
pnpm build && pnpm test                 # the screens, in Chrome, with invented data
cd src-tauri && cargo test              # reader and storage, with synthetic data
```

To compare with a real meter without showing any reading, save a file with `libretita import -o FILE` and run `LIBRETITA_CSV=FILE cargo test -- --ignored --nocapture`. Delete the file afterwards.

If the computer denies access to the meter, the cable is pulled halfway, or the meter is not in PC mode, the app says so and saves nothing from that attempt. On Linux it needs a keychain service such as GNOME Keyring or KWallet.

Readings can also be written down by hand with "Anotar". They are marked in the notebook, and they are the only ones that can be deleted or moved without keeping the old time. A copy saved before that brings the old one back.

The app warns when the meter's clock is wrong: a new reading cannot be older than the previous connection or later than now. Any time can be corrected from the notebook. The meter's own time is always kept, and the exported file has both (`time` and `meter_time`). Older times that nobody can confirm can be marked as doubtful, on screen, on paper and in the export (`doubtful_time`).

**If the keychain loses the key, only the recovery code opens the history.** The app shows the code and saves encrypted copies under "Copia de seguridad". Bringing a copy into another computer adds its readings and never removes any. Files saved with "Exportar" are not encrypted.
