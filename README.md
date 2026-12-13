# Keyglen

Keyglen is a Linux profile editor for the **wired Kinesis Advantage360 (KB360, SmartSet)**. Remap keys, set tap-and-hold actions, build macros and change indicator colors. It runs without root access or a custom driver. The wireless Advantage360 Pro uses ZMK and isn't supported.

Keyglen is an independent project. Kinesis Corporation does not sponsor or endorse it. Kinesis, Advantage360, SmartSet and v-Drive are trademarks of Kinesis Corporation.

## Run or install

Install a recent stable [Rust toolchain](https://rustup.rs/) with Cargo, then run from this directory:

```sh
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libgl1-mesa-dev xdg-desktop-portal
cargo run --locked
```

To install a desktop launcher, build the package on the Ubuntu system you want to run it on. Packaging requires Python 3.11 or newer to collect license notices:

```sh
./packaging/build-deb.sh
sudo apt install ./target/keyglen_0.1.0_$(dpkg --print-architecture).deb
```

Launch **Keyglen** from Applications or run `keyglen /media/$USER/ADV360` with the actual mount path. The folder argument opens profile 1. Without an argument, Keyglen looks for a mounted `ADV360` volume, then falls back to an offline workspace. Check the path in the bottom bar before saving.

## Edit a keyboard

1. Hold **SmartSet** and tap **Hotkey 3** to expose the v-Drive. In Ubuntu Files, mount `ADV360`. Choose **Open v-Drive** in the editor and select the folder containing `layouts` and `lighting`.
2. Choose profile 1–9 and a layer. Profile 0 is reserved. Selecting a profile in the app doesn't switch the hardware.
3. Click a key, then an action to remap it. **Tap & hold** and **Macro** are drafts until you click **Apply**; do that before changing keys or saving. In a macro, enter tokens like `-lctr c +lctr` for Ctrl+C, or append text using the US keyboard layout. Use **Indicators** to change any of the six LEDs. The preview isn't live device telemetry.
4. Review **Profile tools → View SmartSet files**. Use Ctrl+Z / Ctrl+Shift+Z to undo or redo. **Save profile** (Ctrl+S) writes changes to the displayed folder. The editor doesn't modify firmware or `settings.txt`.
5. Eject the volume in Files and wait for completion **before** pressing SmartSet + Hotkey 3 again to close it. Use SmartSet + the profile number to activate your layout.

## Offline profiles and backups

Offline profiles live in `${XDG_DATA_HOME:-$HOME/.local/share}/keyglen`. To transfer one, save it, open the target v-Drive profile, then choose **Profile tools → Import profile**. Select the offline source number, review, and save. Import replaces the layout and, if both profiles have a lighting file, its indicators. **Export profile** creates a new `profile-N` subfolder; point Import at that subfolder and choose the same number.

If you used the earlier `advantage360` build, its offline profiles and backups stay in `${XDG_DATA_HOME:-$HOME/.local/share}/advantage360`. Select that folder when importing a profile into Keyglen.

Before saving, the app checks changed files against the versions it loaded and backs up their previous contents under `backups/` in the offline workspace. Macros are plain text, including in backups. Don't store secrets in them. Unknown records are preserved when editing individual keys, but may not appear in the visual layout. Firmware support varies by version.

References: [Kinesis support and user manual](https://kinesis-ergo.com/support/kb360ss/), [direct programming guide](https://kinesis-ergo.com/wp-content/uploads/Adv360-SmartSet-Direct-Programming-Guide-Version-8-8-25.pdf), [action tokens](https://kinesis-ergo.com/wp-content/uploads/Adv360-SmartSet-Direct-Programming-Action-Tokens-v3-31-23.pdf).

## License

Keyglen's code and original artwork are available under the [MIT License](LICENSE). This license does not cover third-party software, fonts, trademarks or Kinesis documentation.

The Ubuntu package includes the project license and dependency notices in `/usr/share/doc/keyglen/copyright`. If you redistribute a binary outside the package, include the notices from its `usr/share/doc/keyglen/` directory alongside it.
