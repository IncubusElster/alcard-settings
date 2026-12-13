# Alcard Settings and Hello

The console workspace contains the Ratatui Settings frontend, the Hello wizard, its setup protocol and the privileged local backend. Launch `alcard-settings` for Settings or `alcard-settings --hello` for first boot. The backend installs at `/usr/sbin/alcard-setupd` with mode 0700.

The graphical workspace builds `alcard-settings-gui` for the Alcard desktop. It uses the same settings browser with Shell window chrome, navigation keys and session polkit authorization. The graphical APK is installed by the Shell session.

Clone this repository recursively to obtain the pinned shared libraries. Run the following commands from the checkout.

```sh
cargo test --manifest-path rust/Cargo.toml --workspace --locked
cargo build --manifest-path rust/Cargo.toml --release --bins --locked
cargo build --manifest-path gui/Cargo.toml --release --locked
```

The first-boot dispatcher, login configuration, desktop entry, radio defaults and battery service are included under `scripts/`. The shared library submodule supplies themes and the BlueZ pairing agent. Both Settings frontends use the same agent as Files via the pairing feature of `alcard-settings-core`. Outgoing Object Push transfers are initiated in Files. To build the signed APK with the Alcard integration checkout, set `ALCARD_HELLO_SOURCE` to this checkout when running its `scripts/build-hello.sh build` in the prepared Alpine aarch64 builder. Cardputer keyboard maps and expansion access rules are supplied by the device image.

Original software is GPL-3.0-or-later. Copyright (C) 2026 Alcard contributors. See [LICENSE](LICENSE). The shared library submodule retains its own dependency and font notices.

Graphical Settings uses the shared gilrs backend for controllers and Wayland for its window and keyboard. Graphical lists leave the third softkey empty. They load on entry and reload after changes. Terminal Settings keeps 6 for manual refresh. The graphical timezone picker opens the filter with 7, Tab or the controller Y button. Enter applies the filter and Esc discards the edit.
