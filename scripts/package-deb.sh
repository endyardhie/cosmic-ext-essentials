#!/bin/sh
set -eu
umask 022
cd "$(dirname "$0")/.."

profile=${1:-release}
case "$profile" in
    release|debug) ;;
    *) printf '%s\n' 'Usage: scripts/package-deb.sh [release|debug]' >&2; exit 2 ;;
esac
target=${CARGO_TARGET_DIR:-target}/"$profile"
version=$("$target"/cosmic-ext-essentials --version | awk '{print $NF}')
arch=$(dpkg --print-architecture)
case "$arch" in
    amd64) triple=x86_64-unknown-linux-gnu ;;
    arm64) triple=aarch64-unknown-linux-gnu ;;
    *) exit 1 ;;
esac
case "$(readelf -h "$target"/cosmic-ext-essentials | awk -F: '/Machine:/{gsub(/^ +/,"",$2); print $2}')" in
    "Advanced Micro Devices X86-64") test "$arch" = amd64 ;;
    AArch64) test "$arch" = arm64 ;;
    *) exit 1 ;;
esac

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p dist "$stage/DEBIAN" "$stage/usr/bin" "$stage/usr/lib/cosmic-ext-essentials" \
    "$stage/usr/share/applications" "$stage/usr/share/metainfo" "$stage/usr/share/polkit-1/actions" \
    "$stage/usr/share/icons/hicolor/scalable/apps" "$stage/usr/share/icons/hicolor/symbolic/apps" \
    "$stage/usr/share/doc/cosmic-ext-essentials" "$stage/usr/lib/systemd/user"
chmod 0755 "$stage"

install -m 0755 "$target/cosmic-ext-essentials" "$target/cosmic-essentials-panel" "$stage/usr/bin/"
install -m 0755 "$target/cosmic-essentials-greeter" "$stage/usr/lib/cosmic-ext-essentials/"
strip --strip-unneeded "$stage"/usr/bin/* "$stage"/usr/lib/cosmic-ext-essentials/*
install -m 0644 resources/applications/*.desktop "$stage/usr/share/applications/"
install -m 0644 resources/metainfo/*.xml "$stage/usr/share/metainfo/"
install -m 0644 resources/polkit/*.policy "$stage/usr/share/polkit-1/actions/"
install -m 0644 resources/systemd/* "$stage/usr/lib/systemd/user/"
install -m 0644 resources/icons/*-symbolic.svg "$stage/usr/share/icons/hicolor/symbolic/apps/"
install -m 0644 resources/icons/io.github.endyardhie.CosmicEssentials.svg "$stage/usr/share/icons/hicolor/scalable/apps/"
install -m 0644 README.md docs/COMPATIBILITY.md docs/RECOVERY.md LICENSE debian/copyright "$stage/usr/share/doc/cosmic-ext-essentials/"
python3 scripts/dependency-notices.py "$triple" > "$stage/third-party.txt"
gzip -n -9 -c "$stage/third-party.txt" > "$stage/usr/share/doc/cosmic-ext-essentials/third-party.txt.gz"
rm "$stage/third-party.txt"
gzip -n -9 -c CHANGELOG.md > "$stage/usr/share/doc/cosmic-ext-essentials/changelog.gz"

deps=$(dpkg-shlibdeps -O "$stage"/usr/bin/* "$stage"/usr/lib/cosmic-ext-essentials/* | sed -n 's/^shlibs:Depends=//p')
test -n "$deps"
awk -v v="$version" -v a="$arch" -v d="$deps" '
  /^Maintainer:/ { maintainer=$0 }
  /^Homepage:/ { homepage=$0 }
  /^Package:/ { package=1; print; print "Version: " v; print maintainer; print homepage; print "Section: utils"; print "Priority: optional"; next }
  package && /^Architecture:/ { print "Architecture: " a; next }
  package { sub(/\$\{shlibs:Depends\}/, d); print }
' debian/control > "$stage/DEBIAN/control"

artifact="dist/cosmic-ext-essentials_${version}_${arch}.deb"
package_tmp=$(mktemp dist/.package.XXXXXX)
manifest_tmp=$(mktemp dist/.checksums.XXXXXX)
trap 'rm -rf "$stage"; rm -f "$package_tmp" "$manifest_tmp"' EXIT
dpkg-deb -Zxz -z3 --threads-max=2 --root-owner-group --build "$stage" "$package_tmp"
chmod 0644 "$package_tmp"
mv "$package_tmp" "$artifact"
(cd dist && sha256sum "${artifact#dist/}") > "$manifest_tmp"
chmod 0644 "$manifest_tmp"
mv "$manifest_tmp" dist/SHA256SUMS
