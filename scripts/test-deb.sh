#!/bin/sh
set -eu
test "$#" -eq 1
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir -p "$root/var/lib/dpkg" "$root/home/smoke"
touch "$root/var/lib/dpkg/status" "$root/home/smoke/user-data"
fakeroot -- dpkg --root="$root" --log="$root/dpkg.log" --force-not-root --force-depends --install "$1"
dpkg-query --admindir="$root/var/lib/dpkg" --show cosmic-ext-essentials
"$root/usr/bin/cosmic-ext-essentials" --version
for desktop in "$root"/usr/share/applications/*.desktop; do
    desktop-file-validate "$desktop"
done
test "$(find "$root/usr/share/applications" -name '*.desktop' | wc -l)" -eq 4
test -x "$root/usr/lib/cosmic-ext-essentials/cosmic-essentials-greeter"
test -f "$root/usr/lib/systemd/user/cosmic-essentials-updates.timer"
grep -Fxq 'X-HostWaylandDisplay=true' "$root/usr/share/applications/io.github.endyardhie.CosmicEssentials.ShowDesktop.desktop"
fakeroot -- dpkg --root="$root" --log="$root/dpkg.log" --force-not-root --remove cosmic-ext-essentials
test ! -e "$root/usr/bin/cosmic-ext-essentials"
test ! -e "$root/usr/share/polkit-1/actions/io.github.endyardhie.CosmicEssentials.policy"
test -f "$root/home/smoke/user-data"
