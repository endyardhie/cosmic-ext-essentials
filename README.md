<div align="center">

<img src="resources/icons/io.github.endyardhie.CosmicEssentials.svg" alt="COSMIC Essentials logo" width="112">

# COSMIC Essentials

**Everyday desktop tools for COSMIC**

Show the desktop, see your network speed, find your system settings, and keep a backup of your panel layout.

[⬇ Download v0.1.0](https://github.com/endyardhie/cosmic-ext-essentials/releases/tag/v0.1.0) · [Explore the features](#what-you-can-do) · [Check compatibility](docs/COMPATIBILITY.md)

</div>

![The COSMIC Essentials overview showing system information and available tools](docs/screenshots/overview.png)

COSMIC Essentials is an independent community app by Endy Ardhie. It uses the
same native COSMIC interface as the desktop and follows your light or dark theme.
The app supports English and Bahasa Indonesia.

## What you can do

| Feature | What it does |
| --- | --- |
| 🖥️ **Show Desktop** | Clear the current workspace with one click. Click again to restore the windows Essentials minimized. |
| ↕️ **Network Speed** | See live download and upload speeds in your panel. Pick an interface or let Essentials choose. |
| 📊 **System Monitor** | Keep CPU and memory use visible from the panel. |
| 🔗 **Desktop shortcuts** | Create shortcuts to apps, folders, files, and websites. |
| ▤ **Panel layouts** | Preview a classic bottom panel, a minimal layout, or a panel and dock before applying changes. |
| 🔋 **Hardware at a glance** | Check battery health, temperatures, and available brightness controls. |
| 📦 **Backup and restore** | Preview imports and undo changes to the Essentials, panel, and battery settings covered by backups. |

[View Panel & Dock](docs/screenshots/panel.png)

## Get started

1. Use a COSMIC Wayland session. The local AMD64 build was tested on Pop!_OS 26.04.
2. Download the AMD64 DEB and `SHA256SUMS` from [Release v0.1.0](https://github.com/endyardhie/cosmic-ext-essentials/releases/tag/v0.1.0). Both files go in the same folder. You can verify the download with `sha256sum -c SHA256SUMS`.
3. Open a terminal in the folder containing the package and install it with APT. For version 0.1.0 on AMD64, run the following.

   ```sh
   sudo apt install ./cosmic-ext-essentials_0.1.0_amd64.deb
   ```

4. Open **COSMIC Essentials** from Applications.
5. Go to **Applets** and choose **Enable on panel** beside an Essentials applet, then review and apply the change. You can also add the applets through **COSMIC Settings → Desktop → Panel → Applets**.

For a keyboard shortcut, open the **Desktop** page and follow its link to
COSMIC Keyboard Settings. Use `cosmic-ext-essentials --show-desktop` as the
custom command. Choose a key combination that is free on your system.

## Using Essentials alongside other extensions

Existing extensions such as Minimon and COSMIC Night Light can stay installed.
Essentials registers its own applets, and you choose which ones appear on the panel.

- **Monitoring.** If Minimon already gives you the readings you want, keep using it. Choose one monitor or one network-speed indicator per panel to avoid duplicate readings.
- **Show Desktop.** Assign a shortcut to one Show Desktop action at a time. Each implementation tracks the windows it minimized separately.
- **Night Light.** Essentials opens a supported Night Light settings page when one is available. Your existing Night Light provider continues to handle the display.
- **Layout presets.** Preview the changes first. Presets retain existing applet lists. A preset that hides the dock also hides the applets in that dock until you show it again.

## Updates and removal

Open **Updates → Check now** to see whether a stable release is available. You
can opt into checks while the app is open, or enable the optional daily schedule.
Essentials verifies the checksum before saving a downloaded package. Install the
downloaded DEB with APT.

Before removing the package, remove its applets through COSMIC Settings and
disable the daily schedule if you enabled it. APT preserves your user settings,
shortcuts, and backups.

```sh
sudo apt remove cosmic-ext-essentials
```

## Compatibility and support

Version 0.1.0 ships an AMD64 package tested on Pop!_OS 26.04. Hardware controls
appear when the system provides the required interfaces. The ARM64 build is
configured in CI, and ARM64 desktop use still needs runtime testing. The [compatibility matrix](docs/COMPATIBILITY.md)
lists the supported features, test results, and current limits.

Automatic login is optional and requires administrator authentication. It
allows someone with physical access to enter the selected account at startup.
See the [recovery guide](docs/RECOVERY.md) before enabling it.

For an issue report, include your distribution, COSMIC version, the affected
feature, and the steps to reproduce it. The **Overview** page shows the version
and architecture details.

## Build from source

<details>
<summary>Build and test the Debian package</summary>

On Ubuntu or Pop!_OS, install Rust through rustup and install the development tools.

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libudev-dev libegl-dev libgbm-dev libdrm-dev \
  dpkg-dev desktop-file-utils fakeroot python3
cargo test --locked --workspace
cargo build --locked --workspace --release
scripts/package-deb.sh
scripts/test-deb.sh dist/*.deb
```

The package and its checksum appear in `dist/`. CI builds AMD64 and ARM64
packages. Draft releases use a manually started workflow and an existing version tag.

</details>

## License

COSMIC Essentials is an independent community project. COSMIC is a trademark of
System76, Inc. The project's source is [GPL-3.0-or-later](LICENSE). Packaged
binaries include components distributed under GPL version 3, and dependency
notices are included with the package.
