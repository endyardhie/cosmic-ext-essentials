# COSMIC Essentials

- Keep the application native to COSMIC. Use the locked Libcosmic revision and the
  platform's settings and applet interfaces.
- Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`
  and `cargo test --workspace --locked` before release.
- Validate external inputs and use explicit previews for configuration imports and
  replacements. Keep privileged work in the platform service that owns the setting.
- Update `docs/COMPATIBILITY.md` when support or validation changes. Test on COSMIC
  before claiming runtime compatibility.
- Keep release builds reproducible from Cargo.lock. Creating a remote repository,
  publishing, and submitting upstream changes require the owner's approval.
