#!/bin/sh
# Builds the Linux library and puts the folder to copy into PengVIn's mods folder in
# dist/PandaMart. The photos, pandamart.ini and the licences come from an unpacked
# release ZIP, the only argument.
set -eu
release=$(cd "${1:?the folder of an unpacked release ZIP}" && pwd)
cd "$(dirname "$0")/.."
out=dist/PandaMart
dll=$(cd "$release/mods" && ls phonemod-v*.dll)
version=${dll#phonemod-v}
version=${version%.dll}
cd pengvin
cargo test --release --locked ${CARGO_FLAGS:-}
cargo build --release --locked ${CARGO_FLAGS:-}
cd ..

rm -rf "$out"
mkdir -p "$out"
cp -R "$release/mods/catalog" "$release/mods/pandamart.ini" "$release"/LICENSE-*.txt "$out/"
tr -d '\r' <"$release/NOTICE.txt" | sed \
    -e 's|^This package supplies .*|This package supplies libphonemod.so, the Linux library for PengVIn.|' \
    -e '/^The complete source, build scripts and shaders are in source.zip/d' \
    -e "s|^Source commit .*|Source commit $(git rev-parse HEAD).|" >"$out/NOTICE.txt"
sed "s/@VERSION@/$version/" pengvin/mod.toml >"$out/mod.toml"
strip --strip-debug -o "$out/libphonemod.so" pengvin/target/release/libphonemod.so
sha256sum "$out/libphonemod.so"
