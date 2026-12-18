# COSMIC Essentials

![COSMIC Essentials logo](resources/icons/io.github.endyardhie.CosmicEssentials.svg)

A native Rust settings application and panel applets for COSMIC Desktop, developed
by Endy Ardhie. COSMIC Essentials is an independent community project.

## Features

- Show Desktop minimizes windows on the active workspace and restores the ones it
  minimized. The panel applet and keyboard shortcut use the same session state.
- Create and edit Desktop shortcuts for installed apps, files, folders and web
  addresses. App discovery uses XDG desktop entries and Flatpak exports.
- Use Network Speed and System Monitor as independent COSMIC panel applets.
- Preview panel layouts and enable bundled applets while preserving existing
  settings. Open native COSMIC settings directly from Essentials.
- See battery health, brightness controls and available system and hardware readings.
- Export managed configuration, preview imports and restore earlier settings.
- Check GitHub Releases and download the Debian package after SHA-256 verification.

English and Bahasa Indonesia follow the session locale. See the
[compatibility matrix](docs/COMPATIBILITY.md) for supported interfaces and test
coverage.

![Overview running in COSMIC](docs/screenshots/overview.png)

[Panel & Dock](docs/screenshots/panel.png) · [Hardware in Bahasa Indonesia](docs/screenshots/hardware-id.png)

## Install

From the directory containing the package, install the build for your architecture.

```sh
sudo apt install ./cosmic-ext-essentials_0.1.0_amd64.deb
```

Open **COSMIC Essentials** from Applications. Add applets from **Applets** in
Essentials, or from **COSMIC Settings → Desktop → Panel → Applets**. A custom shortcut
can run the same action as the Show Desktop applet.

```sh
cosmic-ext-essentials --show-desktop
```

Review changes before applying a preset, importing a backup or changing automatic
login. Automatic login needs the installed policy and administrator authentication.
[Greeter recovery instructions](docs/RECOVERY.md)

## Updates

Use **Check now** or enable **Automatic checks**. Automatic checks run on launch and
once a day while Essentials is open. **Enable schedule** runs a daily one-shot
check through the user systemd timer, including when the window is closed. The
timer is optional. There is also a command for a one-shot check.

```sh
cosmic-ext-essentials --check-updates
```

Install a verified download using `sudo apt install ./<package-file>.deb` from its
directory. A future signed APT source can use the usual APT update mechanism.

## Uninstall

Remove bundled applets through COSMIC Settings before uninstalling to remove their
references from the panel. Use the System page or the recovery guide to revert
an automatic-login change if desired. Disable any update schedule in the Updates
page before removing the package. APT removal preserves your user settings,
shortcuts and backups.

```sh
sudo apt remove cosmic-ext-essentials
```

## Build and test

Install Rust through rustup and use a native COSMIC Wayland session for GUI and
applet testing. On Ubuntu or Pop!_OS, install the build dependencies.

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libudev-dev libegl-dev libgbm-dev libdrm-dev \
  dpkg-dev desktop-file-utils fakeroot python3
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --workspace --release
scripts/package-deb.sh
scripts/test-deb.sh dist/*.deb
```

GitHub Actions uses native AMD64 and ARM64 runners to build packages. The draft
release workflow requires an existing version tag and a manual run.

## License

Project source is GPL-3.0-or-later. Packaged binaries include components available
under GPL-3.0-only and are distributed under GPL version 3. The Debian package
contains dependency notices. [License](LICENSE) · [Upstream notes](docs/COMPATIBILITY.md)
