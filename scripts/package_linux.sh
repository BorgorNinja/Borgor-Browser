#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 3 ]]; then
  echo "Usage: $0 <binary_path> <version> <out_dir>" >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_PATH="$(readlink -f "$1")"
VERSION="${2#v}"
OUT_DIR="$(mkdir -p "$3" && readlink -f "$3")"

if [[ ! -f "${BIN_PATH}" ]]; then
  echo "Error: binary not found at ${BIN_PATH}" >&2
  exit 1
fi

DESKTOP_FILE="${ROOT_DIR}/packaging/borgor-browser.desktop"
ICON_FILE="${ROOT_DIR}/packaging/borgor-browser.svg"
ICON_PNG_FILE="${ROOT_DIR}/packaging/borgor-browser.png"
INSTALL_SCRIPT="${ROOT_DIR}/scripts/install.sh"
PKGBUILD_TMPL="${ROOT_DIR}/packaging/PKGBUILD"

STAGE="$(mktemp -d)"
trap 'rm -rf "${STAGE}"' EXIT

echo "==> Packaging borgor-browser v${VERSION} into ${OUT_DIR}"

# 1. Universal portable .tar.gz bundle (works on any Linux distro via ./install.sh)
TAR_NAME="borgor-browser-${VERSION}-linux-x86_64"
TAR_STAGE="${STAGE}/${TAR_NAME}"
mkdir -p "${TAR_STAGE}"
install -m 0755 "${BIN_PATH}" "${TAR_STAGE}/borgor-browser"
install -m 0644 "${DESKTOP_FILE}" "${TAR_STAGE}/borgor-browser.desktop"
install -m 0644 "${ICON_FILE}" "${TAR_STAGE}/borgor-browser.svg"
install -m 0755 "${INSTALL_SCRIPT}" "${TAR_STAGE}/install.sh"
if [[ -f "${ROOT_DIR}/README.md" ]]; then
  install -m 0644 "${ROOT_DIR}/README.md" "${TAR_STAGE}/README.md"
fi
if [[ -f "${ROOT_DIR}/LICENSE" ]]; then
  install -m 0644 "${ROOT_DIR}/LICENSE" "${TAR_STAGE}/LICENSE"
fi
tar -C "${STAGE}" -czf "${OUT_DIR}/${TAR_NAME}.tar.gz" "${TAR_NAME}"
TAR_SHA256="$(sha256sum "${OUT_DIR}/${TAR_NAME}.tar.gz" | awk '{print $1}')"

# 2. Debian / Ubuntu / Mint / Pop!_OS .deb
if command -v dpkg-deb >/dev/null 2>&1; then
  DEB_ROOT="${STAGE}/deb"
  mkdir -p \
    "${DEB_ROOT}/DEBIAN" \
    "${DEB_ROOT}/usr/bin" \
    "${DEB_ROOT}/usr/share/applications" \
    "${DEB_ROOT}/usr/share/icons/hicolor/scalable/apps"

  install -m 0755 "${BIN_PATH}" "${DEB_ROOT}/usr/bin/borgor-browser"
  install -m 0644 "${DESKTOP_FILE}" "${DEB_ROOT}/usr/share/applications/borgor-browser.desktop"
  install -m 0644 "${ICON_FILE}" "${DEB_ROOT}/usr/share/icons/hicolor/scalable/apps/borgor-browser.svg"
  INSTALLED_KB="$(du -sk "${DEB_ROOT}/usr" | awk '{print $1}')"

  cat > "${DEB_ROOT}/DEBIAN/control" <<EOF
Package: borgor-browser
Version: ${VERSION}
Section: web
Priority: optional
Architecture: amd64
Installed-Size: ${INSTALLED_KB}
Maintainer: BorgorNinja <borgorninja@users.noreply.github.com>
Homepage: https://github.com/BorgorNinja/Borgor-Browser
Depends: libc6, libgtk-3-0t64 | libgtk-3-0, libdbus-glib-1-2, libasound2t64 | libasound2, libx11-6, libx11-xcb1, libxcomposite1, libxdamage1, libxext6, libxfixes3, libxrandr2, libxtst6, libxkbcommon0, libgl1, libegl1, libnss3, ca-certificates
Description: Modern Rust desktop browser powered by bundled Mozilla Gecko
 Borgor Browser is a Rust (egui/eframe + X11) browser frontend with a bundled
 official Mozilla Firefox Gecko engine built directly into the executable.
EOF

  chmod 0755 "${DEB_ROOT}/DEBIAN"
  chmod 0644 "${DEB_ROOT}/DEBIAN/control"
  dpkg-deb --build --root-owner-group "${DEB_ROOT}" "${OUT_DIR}/borgor-browser_${VERSION}_amd64.deb"
fi

# 3. Fedora / RHEL / openSUSE / Alma / Rocky .rpm
if command -v rpmbuild >/dev/null 2>&1; then
  RPM_TOP="${STAGE}/rpmbuild"
  mkdir -p "${RPM_TOP}"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
  cp "${BIN_PATH}" "${RPM_TOP}/SOURCES/borgor-browser"
  cp "${DESKTOP_FILE}" "${RPM_TOP}/SOURCES/borgor-browser.desktop"
  cp "${ICON_FILE}" "${RPM_TOP}/SOURCES/borgor-browser.svg"

  cat > "${RPM_TOP}/SPECS/borgor-browser.spec" <<EOF
%global debug_package %{nil}
%global __strip /bin/true
%global _build_id_links none

Name:           borgor-browser
Version:        ${VERSION}
Release:        1
Summary:        Modern Rust desktop browser powered by bundled Mozilla Gecko
License:        MIT
URL:            https://github.com/BorgorNinja/Borgor-Browser
AutoReqProv:    no
Requires:       libgtk-3.so.0()(64bit)
Requires:       libgdk-3.so.0()(64bit)
Requires:       libdbus-1.so.3()(64bit)
Requires:       libdbus-glib-1.so.2()(64bit)
Requires:       libasound.so.2()(64bit)
Requires:       libX11.so.6()(64bit)
Requires:       libX11-xcb.so.1()(64bit)
Requires:       libXcomposite.so.1()(64bit)
Requires:       libXdamage.so.1()(64bit)
Requires:       libXext.so.6()(64bit)
Requires:       libXfixes.so.3()(64bit)
Requires:       libXrandr.so.2()(64bit)
Requires:       libXtst.so.6()(64bit)
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libGL.so.1()(64bit)
Requires:       libnss3.so()(64bit)

%description
Borgor Browser is a native Rust desktop frontend paired with an official
Mozilla Firefox Gecko engine bundled inside the executable.

%install
mkdir -p %{buildroot}%{_bindir}
mkdir -p %{buildroot}%{_datadir}/applications
mkdir -p %{buildroot}%{_datadir}/icons/hicolor/scalable/apps
install -m 0755 %{_sourcedir}/borgor-browser %{buildroot}%{_bindir}/borgor-browser
install -m 0644 %{_sourcedir}/borgor-browser.desktop %{buildroot}%{_datadir}/applications/borgor-browser.desktop
install -m 0644 %{_sourcedir}/borgor-browser.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/borgor-browser.svg

%files
%{_bindir}/borgor-browser
%{_datadir}/applications/borgor-browser.desktop
%{_datadir}/icons/hicolor/scalable/apps/borgor-browser.svg
EOF

  rpmbuild -bb \
    --target x86_64 \
    --define "_topdir ${RPM_TOP}" \
    --define "_binary_payload w6.gzdio" \
    "${RPM_TOP}/SPECS/borgor-browser.spec"

  cp "${RPM_TOP}"/RPMS/x86_64/borgor-browser-*.rpm "${OUT_DIR}/borgor-browser-${VERSION}-1.x86_64.rpm"
fi

# 4. Arch Linux / EndeavourOS / Manjaro .pkg.tar.zst + PKGBUILD
if command -v zstd >/dev/null 2>&1; then
  ARCH_ROOT="${STAGE}/arch"
  mkdir -p \
    "${ARCH_ROOT}/usr/bin" \
    "${ARCH_ROOT}/usr/share/applications" \
    "${ARCH_ROOT}/usr/share/icons/hicolor/scalable/apps"

  install -m 0755 "${BIN_PATH}" "${ARCH_ROOT}/usr/bin/borgor-browser"
  install -m 0644 "${DESKTOP_FILE}" "${ARCH_ROOT}/usr/share/applications/borgor-browser.desktop"
  install -m 0644 "${ICON_FILE}" "${ARCH_ROOT}/usr/share/icons/hicolor/scalable/apps/borgor-browser.svg"
  INSTALLED_BYTES="$(du -sb "${ARCH_ROOT}/usr" | awk '{print $1}')"
  BUILD_EPOCH="$(date +%s)"

  cat > "${ARCH_ROOT}/.PKGINFO" <<EOF
pkgname = borgor-browser-bin
pkgbase = borgor-browser-bin
pkgver = ${VERSION}-1
pkgdesc = Native Rust desktop browser powered by bundled Mozilla Gecko
url = https://github.com/BorgorNinja/Borgor-Browser
builddate = ${BUILD_EPOCH}
packager = BorgorNinja CI <borgorninja@users.noreply.github.com>
size = ${INSTALLED_BYTES}
arch = x86_64
license = MIT
provides = borgor-browser
conflict = borgor-browser
depend = gtk3
depend = dbus-glib
depend = alsa-lib
depend = libx11
depend = libxcb
depend = libxcomposite
depend = libxdamage
depend = libxext
depend = libxfixes
depend = libxrandr
depend = libxtst
depend = libxkbcommon
depend = libglvnd
depend = nss
depend = ca-certificates
EOF

  tar -C "${ARCH_ROOT}" -cf - .PKGINFO usr | zstd -q -9 -T0 -o "${OUT_DIR}/borgor-browser-${VERSION}-1-x86_64.pkg.tar.zst"
fi

sed \
  -e "s/^pkgver=.*/pkgver=${VERSION}/" \
  -e "s/^sha256sums=.*/sha256sums=('${TAR_SHA256}')/" \
  "${PKGBUILD_TMPL}" > "${OUT_DIR}/PKGBUILD"

# 5. Universal .AppImage (runs on any glibc-based Linux distro without install)
if command -v appimagetool >/dev/null 2>&1; then
  APPDIR="${STAGE}/BorgorBrowser.AppDir"
  mkdir -p \
    "${APPDIR}/usr/bin" \
    "${APPDIR}/usr/share/applications" \
    "${APPDIR}/usr/share/icons/hicolor/scalable/apps"

  install -m 0755 "${BIN_PATH}" "${APPDIR}/usr/bin/borgor-browser"
  install -m 0644 "${DESKTOP_FILE}" "${APPDIR}/borgor-browser.desktop"
  install -m 0644 "${DESKTOP_FILE}" "${APPDIR}/usr/share/applications/borgor-browser.desktop"
  install -m 0644 "${ICON_FILE}" "${APPDIR}/borgor-browser.svg"
  install -m 0644 "${ICON_PNG_FILE}" "${APPDIR}/.DirIcon"
  install -m 0644 "${ICON_PNG_FILE}" "${APPDIR}/borgor-browser.png"
  install -m 0644 "${ICON_FILE}" "${APPDIR}/usr/share/icons/hicolor/scalable/apps/borgor-browser.svg"

  cat > "${APPDIR}/AppRun" <<'EOF'
#!/usr/bin/env sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/borgor-browser" "$@"
EOF
  chmod 0755 "${APPDIR}/AppRun"

  ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 appimagetool --no-appstream "${APPDIR}" "${OUT_DIR}/Borgor_Browser-${VERSION}-x86_64.AppImage"
fi

(
  cd "${OUT_DIR}"
  rm -f SHA256SUMS.txt
  sha256sum ./* > SHA256SUMS.txt
)

ls -lh "${OUT_DIR}"
