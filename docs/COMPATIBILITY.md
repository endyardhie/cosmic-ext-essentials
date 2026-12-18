# Compatibility

## Supported environment

COSMIC Essentials targets native COSMIC on Wayland. The reference machine is an
AMD64 HP Spectre x360 with Pop!_OS 26.04 LTS, COSMIC Settings 1.12.0 and
cosmic-comp build `78c4065`. Hardware is discovered at runtime. The local system
advertised COSMIC toplevel-info v3, toplevel-management v4, foreign toplevel-list,
and ext-workspace. It has an internal battery and Intel screen backlight. The
kernel did not expose a standard keyboard backlight, charge threshold, or
illuminance sensor on this device.

Ubuntu and Debian with equivalent COSMIC components are target distributions.
The locally tested AMD64 package uses Pop!_OS 26.04 system libraries. The hosted
AMD64 job builds against Ubuntu 24.04. The ARM64 workflow compiles and runs automated checks on the ARM64 runner when
invoked. Desktop runtime behavior on ARM64 is untested.

## Feature matrix

| Area | Implementation | Limits |
| --- | --- | --- |
| Overview | OS, COSMIC version, architecture, Wayland globals and D-Bus service discovery | Individual capabilities vary by session and hardware. |
| Show Desktop | Native panel applet, GUI and one-shot command. Works with COSMIC toplevel-info v3, a minimization-capable manager and ext-workspace. | Requires one active workspace at a time. Sticky and multi-workspace windows are skipped. The compositor controls focus and stacking. |
| Desktop shortcuts | Search XDG apps and Flatpak exports. Create and edit application, file, folder and HTTP(S) shortcuts. | AppImages appear if registered by a desktop entry. Icon placement and sizing depend on the installed desktop provider. |
| Hot corner, workspaces and shortcuts | Opens the relevant native COSMIC Settings page when advertised. | Uses upstream options. Add Super+D as a custom shortcut if desired. |
| Panel and dock | Native settings links for arrangement, sizes, positioning, opacity and dock visibility. Three previewable presets preserve applet lists and additional panels. | Presets target the standard Panel and Dock configuration. Colored tray icons need an upstream setting. |
| Network Speed | Native applet with 1–60 second refresh, active default route or a selected interface, and byte or bit units. Horizontal panels show both rates on one line. | Vertical or space-constrained panels use an icon that opens the detailed rates. Limited to interfaces visible in Linux network counters. |
| Battery | Detects and configures the supported native percentage display. Reads charge, health and threshold from standard power supply attributes where exposed. | Charge threshold is read-only. |
| Appearance | Hooks into the native COSMIC settings for theme, font, icons, accent, panel opacity and available accessibility settings. | Compositor animation and motion controls depend on upstream. |
| Night Light | Prefers an advertised native settings entry. Recognizes the installed COSMIC Night Light settings launcher. | Essentials does not implement a gamma fallback. Community Night Light compatibility remains with that project. |
| Backlights | Reads screen and keyboard brightness and uses systemd-logind to change the selected device. | Controls require standard kernel attributes and D-Bus support. Keyboard brightness writes are untested on hardware here. Ambient sensing is detection only. |
| Sensors and system monitoring | hwmon temperature and fan readings, sysfs SSD totals and compatible GPU usage, CPU load and memory. Native System Monitor applet shows CPU and RAM. | GPU busy counters and fan RPM depend on the driver. Advanced function-key diagnostics are pending. |
| Automatic login | Fixed-path, single-purpose Polkit helper for the stock COSMIC Greeter service. Preserves other TOML fields and creates a root-only backup. | Authenticated writes and reboot behavior require a disposable COSMIC installation for validation. Custom greetd configurations are unsupported. |
| Startup, editor and clipboard | Opens upstream startup and default-app settings. | Dedicated editor configuration and clipboard history management are pending. |
| Applet manager | Search installed entries, see origin and active state, preview changes to bundled applets, and open native panel and dock arrangements. | Third-party package installation, removal and comprehensive version and license metadata are pending. |
| Backup and restore | Scoped JSON export, preview, defaults and versioned undo for Essentials preferences and selected COSMIC panel and battery settings. | Native settings modified through external applications are outside automatic history. Backups cover the managed settings listed in the interface. |
| Updates | Stable GitHub Release check, in-app periodic checking, optional systemd user timer, release notes and a SHA-256-verified download. | Package installation uses APT with administrator authorization. A signed repository and a live public release are required for end-to-end release testing. |

## Local verification

- The installed AMD64 0.1.0 package opened its GUI on the reference Pop!_OS
  desktop. A temporary panel on the same live Wayland session launched all
  three installed applets alongside the existing desktop. This was a launch
  check. The two-workspace behavior test used the disposable session.
- The AMD64 application window and all three bundled applets ran under the
  installed COSMIC compositor in a disposable Xvfb-backed desktop session.
- The redesigned Overview and applet switches rendered in an isolated COSMIC
  session. Network Speed displayed both rates on an extra-small horizontal
  panel and used its icon on an extra-small vertical panel.
- Show Desktop minimized and restored two windows, preserved a previously
  minimized window, and kept windows on a second workspace unchanged. Two
  clicks on the real panel button also minimized and restored a test window.
- The automated suite exercised backup previews, stale preview rejection,
  symlink rejection, layout preservation, shortcut collisions, network counter
  resets, release checksums and the greeter configuration editor.
- The AMD64 DEB install and removal smoke test uses fakeroot and a disposable
  dpkg database. The host package database and user configuration are outside
  that test.
- Release assets are published on GitHub. The in-app update checker verifies the
  downloaded DEB against the release checksum. Installing a published update
  through that workflow remains unverified end to end.

## Startup and memory

The optimized AMD64 build committed its first Wayland window buffer in a median
of 410 ms and used 36.2 MiB median resident memory four seconds later. Across
three launches, first-buffer times ranged from 389 to 429 ms and resident memory
from 36.1 to 36.5 MiB. The reference laptop ran a disposable Xvfb-backed COSMIC
session with Wayland tracing.

On the reference laptop, the unoptimized development build took a median of
1,985 ms to commit its first Wayland buffer and used 64.5 MiB median resident
memory four seconds later. Across three launches the ranges were 1,606–2,565 ms
and 64.0–64.8 MiB. This measurement used the disposable Xvfb-backed COSMIC
session with Wayland tracing and a release build compiling in parallel.

## Upstream and community research

- The official templates define the native application and layer-shell applet
  entry points. The workspace pins Libcosmic to `b126d48f19c658ee51058606ef1d65f783c9e74d`.
  [COSMIC Orbit](https://orbit.system76.com/develop/) · [App template](https://github.com/pop-os/cosmic-app-template) · [Applet template](https://github.com/pop-os/cosmic-applet-template) · [Libcosmic](https://github.com/pop-os/libcosmic)
- Window management uses the COSMIC client toolkit for public compositor
  protocols. Default dynamic workspaces can omit persistent IDs, so restoration
  uses session-local toplevel identifiers and current workspace membership.
  [COSMIC Epoch](https://github.com/pop-os/cosmic-epoch) · [Compositor](https://github.com/pop-os/cosmic-comp) · [COSMIC protocols](https://github.com/pop-os/cosmic-protocols)
- Panel registration uses desktop entries with `X-CosmicApplet=true`. Essentials
  recognizes the official battery percentage setting and uses native settings
  pages when present. Config version 1 is checked against the local COSMIC data.
  [Panel](https://github.com/pop-os/cosmic-panel) · [Applets](https://github.com/pop-os/cosmic-applets) · [Settings](https://github.com/pop-os/cosmic-settings) · [Settings Daemon](https://github.com/pop-os/cosmic-settings-daemon)
- App discovery follows XDG application entry conventions used by COSMIC Files
  and the app library. The greeter daemon lists accounts but does not offer a
  privileged setter for automatic login.
  [COSMIC Files](https://github.com/pop-os/cosmic-files) · [App Library](https://github.com/pop-os/cosmic-app-library) · [COSMIC Greeter](https://github.com/pop-os/cosmic-greeter) · [greetd configuration](https://manpages.debian.org/testing/greetd/greetd.5.en.html)
- Minimon already provides several monitoring features on the reference host.
  COSMIC Night Light is installed as a separate application. COSMIC Desktop
  Extras provided a reference for the scope of taskbar and Show Desktop behavior.
  None of these community projects is bundled or installed by Essentials.
  [Minimon](https://github.com/cosmic-ext-orbit/cosmic-ext-applet-minimon) · [COSMIC Night Light](https://github.com/cosmic-nightlight/cosmic-ext-nightlight) · [COSMIC Desktop Extras](https://github.com/jwillmer/cosmic-ext-desktop-extras)

Libcosmic has an MPL-2.0 license, the COSMIC protocol toolkit uses MIT, and the
linked COSMIC panel code is distributed under the upstream GPL-3.0-only terms.
Debian packages include the resolved dependency notices. The draft release
workflow produces a corresponding source archive with locked dependencies.
