# Alcard Settings and Hello

The console workspace contains the Ratatui Settings frontend, the Hello wizard, its setup protocol and the privileged local backend. Launch `alcard-settings` for Settings or `alcard-settings --hello` for first boot. The backend installs at `/usr/sbin/alcard-setupd` with mode 0700.

Clone this repository recursively to obtain the pinned shared libraries. Run the following commands from the checkout.

```sh
cargo test --manifest-path rust/Cargo.toml --workspace --locked
cargo build --manifest-path rust/Cargo.toml --release --bins --locked
```

The first-boot dispatcher, login configuration, desktop entry, radio defaults and battery service are included under `scripts/`. The shared library submodule supplies the themes. To build the signed APK with the Alcard integration checkout, set `ALCARD_HELLO_SOURCE` to this checkout when running its `scripts/build-hello.sh build` in the prepared Alpine aarch64 builder. Cardputer keyboard maps and expansion access rules are supplied by the device image.

Original software is GPL-3.0-or-later. Copyright (C) 2026 Alcard contributors. See [LICENSE](LICENSE). The shared library submodule retains its own dependency and font notices.
