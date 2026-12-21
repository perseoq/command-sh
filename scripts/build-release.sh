#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

VERSION="${VERSION:-1.02}"
TIMESTAMP="${TIMESTAMP:-$(date +%s)}"
DIST="${DIST:-dist}"

mkdir -p "$DIST"
TMP="$(mktemp -d /tmp/com-release-XXXXXX)"
trap 'rm -rf "$TMP"' EXIT

echo "==> Building release binary"
cargo build --release --locked

TARBALL="$DIST/com-v${VERSION}.${TIMESTAMP}.tar.gz"
DEB="$DIST/com-v${VERSION}.${TIMESTAMP}.deb"
RPM="$DIST/com-v${VERSION}.${TIMESTAMP}.rpm"

echo "==> Building tarball $TARBALL"
mkdir -p "$TMP/stage/com-v${VERSION}"
install -m 0755 target/release/com "$TMP/stage/com-v${VERSION}/com"
install -m 0644 README.md LICENSE alias.json "$TMP/stage/com-v${VERSION}/"
tar -czf "$TARBALL" -C "$TMP/stage" "com-v${VERSION}"

echo "==> Building DEB $DEB"
DEB_ROOT="$TMP/debroot"
DEB_CTRL="$TMP/debcontrol"
mkdir -p "$DEB_ROOT/DEBIAN" "$DEB_ROOT/usr/local/bin" "$DEB_ROOT/usr/share/doc/com" "$DEB_CTRL"
install -m 0755 target/release/com "$DEB_ROOT/usr/local/bin/com"
install -m 0644 README.md LICENSE "$DEB_ROOT/usr/share/doc/com/"
install -m 0644 packaging/deb/copyright "$DEB_ROOT/usr/share/doc/com/copyright"
INSTALLED_SIZE="$(du -sk "$DEB_ROOT/usr" | cut -f1)"
sed "s/@INSTALLED_SIZE@/${INSTALLED_SIZE}/" packaging/deb/control > "$DEB_CTRL/control"
install -m 0755 packaging/deb/postinst "$DEB_CTRL/postinst"
install -m 0755 packaging/deb/prerm "$DEB_CTRL/prerm"
chmod 0644 "$DEB_CTRL/control"
(
    cd "$DEB_ROOT"
    find usr -type f -exec md5sum {} + | sort -k2 > "$DEB_CTRL/md5sums"
)
chmod 0644 "$DEB_CTRL/md5sums"
tar --owner=0 --group=0 --numeric-owner -czf "$TMP/control.tar.gz" -C "$DEB_CTRL" .
tar --owner=0 --group=0 --numeric-owner -czf "$TMP/data.tar.gz" -C "$DEB_ROOT" usr
printf '2.0\n' > "$TMP/debian-binary"
( cd "$TMP" && ar rcD "$OLDPWD/$DEB" debian-binary control.tar.gz data.tar.gz )

RPMBUILD_BIN="${RPMBUILD:-$(command -v rpmbuild || true)}"
if [ -n "$RPMBUILD_BIN" ]; then
    echo "==> Building RPM $RPM"
    RPM_TOP="$TMP/rpmtop"
    mkdir -p "$RPM_TOP/BUILD" "$RPM_TOP/RPMS" "$RPM_TOP/SOURCES" "$RPM_TOP/SPECS" "$RPM_TOP/SRPMS"
    install -m 0755 target/release/com "$RPM_TOP/SOURCES/com"
    install -m 0644 README.md LICENSE "$RPM_TOP/SOURCES/"
    RPM_ARGS=(-bb --define "_topdir $RPM_TOP")
    if [ -n "${RPM_MACRO_DIR:-}" ]; then
        RPM_ARGS+=(--define "_rpmconfigdir $RPM_MACRO_DIR")
    fi
    "$RPMBUILD_BIN" "${RPM_ARGS[@]}" packaging/com.spec >/dev/null
    BUILT_RPM="$(find "$RPM_TOP/RPMS" -type f -name '*.rpm' | head -n 1)"
    cp "$BUILT_RPM" "$RPM"
else
    echo "warning: rpmbuild not found; skipping RPM package" >&2
fi

echo "==> Artifacts"
ls -lh "$TARBALL" "$DEB"
if [ -f "$RPM" ]; then
    ls -lh "$RPM"
fi
