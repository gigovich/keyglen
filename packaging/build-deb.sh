#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
arch=$(dpkg --print-architecture)
target=${CARGO_TARGET_DIR:-target}
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
cargo build --release --locked --message-format=json-render-diagnostics > "$root/build.json"
install -Dm755 "$target/release/keyglen" "$root/usr/bin/keyglen"
install -Dm644 packaging/keyglen.desktop "$root/usr/share/applications/keyglen.desktop"
install -Dm644 packaging/keyglen.svg "$root/usr/share/icons/hicolor/scalable/apps/keyglen.svg"
docs="$root/usr/share/doc/keyglen"
install -Dm644 LICENSE "$docs/copyright"
python3 packaging/notices.py < "$root/build.json" >> "$docs/copyright"
rm "$root/build.json"
rust_notice="$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html"
if [ -f "$rust_notice" ]; then
    install -m644 "$rust_notice" "$docs/rust-library.html"
fi
mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<END
Package: keyglen
Version: $version
Section: utils
Priority: optional
Architecture: $arch
Maintainer: Keyglen contributors <local@localhost>
Depends: libc6, libgcc-s1, libgl1, libegl1, libxkbcommon0, libwayland-client0, libx11-6, libxcursor1, libxi6, libxrandr2, xdg-desktop-portal
Description: Independent profile editor for the wired Kinesis Advantage360
END
chmod 755 "$root"
dpkg-deb --root-owner-group --build "$root" "$target/keyglen_${version}_${arch}.deb"
