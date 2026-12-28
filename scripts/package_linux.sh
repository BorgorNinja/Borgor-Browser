#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 3 ]]; then
  echo "Usage: $0 <binary_path> <version> <out_dir>" >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_PATH="$(readlink -f "$1")"
VERSION="${2#v}"
RPM_VERSION="${VERSION%%-*}"
if [[ "${VERSION}" == *-* ]]; then
  RPM_RELEASE="0.${VERSION#*-}"
  RPM_RELEASE="${RPM_RELEASE//-/.}"
else
  RPM_RELEASE="1"
fi
ARCH_PKGVER="${VERSION//-/.}"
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

bundle_gst_plugins() {
  local dest_dir="$1"
  local gst_sys_dir=""
  for cand in /usr/lib/x86_64-linux-gnu/gstreamer-1.0 /usr/lib64/gstreamer-1.0 /usr/lib/gstreamer-1.0; do
    if [[ -d "$cand" ]]; then
      gst_sys_dir="$cand"
      break
    fi
  done
  if [[ -z "$gst_sys_dir" ]]; then
    return 0
  fi
  mkdir -p "$dest_dir"
  local plugins=(
    libgstcoreelements.so libgstplayback.so libgsttypefindfunctions.so
    libgstaudioconvert.so libgstaudioresample.so libgstvideoconvertscale.so
    libgstapp.so libgstisomp4.so libgstmatroska.so libgstlibav.so
    libgstvpx.so libgstopenh264.so libgstx264.so libgstdav1d.so
    libgstopus.so libgstmpg123.so libgsthls.so libgstdash.so
    libgstautodetect.so libgstalsa.so libgstpulseaudio.so
  )
  for p in "${plugins[@]}"; do
    if [[ -f "${gst_sys_dir}/${p}" ]]; then
      install -m 0644 "${gst_sys_dir}/${p}" "${dest_dir}/${p}"
    fi
  done
}

# 1. Universal portable .tar.gz bundle (works on any Linux distro via ./install.sh)
TAR_NAME="borgor-browser-${VERSION}-linux-x86_64"
TAR_STAGE="${STAGE}/${TAR_NAME}"
mkdir -p "${TAR_STAGE}"
install -m 0755 "${BIN_PATH}" "${TAR_STAGE}/borgor-browser"
bundle_gst_plugins "${TAR_STAGE}/gstreamer-1.0"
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
Depends: libc6, libgl1, libegl1, libx11-6, libx11-xcb1, libxkbcommon0, libwayland-client0, libgstreamer1.0-0, libgstreamer-plugins-base1.0-0, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-plugins-bad, gstreamer1.0-plugins-ugly, gstreamer1.0-libav, fonts-dejavu-core, ca-certificates
Description: Modern Rust desktop browser powered by a modular Rust web engine
 Borgor Browser is a native Rust desktop browser powered by BorgorEngine
 (html5ever, Stylo, Taffy, Parley, WebRender, SpiderMonkey, and GStreamer).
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
Version:        ${RPM_VERSION}
Release:        ${RPM_RELEASE}
Summary:        Modern Rust desktop browser powered by a modular Rust web engine
License:        MIT
URL:            https://github.com/BorgorNinja/Borgor-Browser
AutoReqProv:    no
Requires:       libX11.so.6()(64bit)
Requires:       libX11-xcb.so.1()(64bit)
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libGL.so.1()(64bit)
Requires:       libgstreamer-1.0.so.0()(64bit)
Requires:       libgstapp-1.0.so.0()(64bit)
Requires:       libgstvideo-1.0.so.0()(64bit)
Requires:       gstreamer1-plugins-base
Requires:       gstreamer1-plugins-good
Requires:       ca-certificates

%description
Borgor Browser is a native Rust desktop browser powered by BorgorEngine
(html5ever, Stylo, Taffy, Parley, WebRender, SpiderMonkey, and GStreamer).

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
pkgver = ${ARCH_PKGVER}-1
pkgdesc = Native Rust desktop browser powered by a modular Rust web engine
url = https://github.com/BorgorNinja/Borgor-Browser
builddate = ${BUILD_EPOCH}
packager = BorgorNinja CI <borgorninja@users.noreply.github.com>
size = ${INSTALLED_BYTES}
arch = x86_64
license = MIT
provides = borgor-browser
conflict = borgor-browser
depend = libglvnd
depend = libx11
depend = libxcb
depend = libxkbcommon
depend = wayland
depend = gstreamer
depend = gst-plugins-base
depend = gst-plugins-good
depend = gst-plugins-bad
depend = gst-plugins-ugly
depend = gst-libav
depend = ca-certificates
EOF

  tar -C "${ARCH_ROOT}" -cf - .PKGINFO usr | zstd -q -9 -T0 -o "${OUT_DIR}/borgor-browser-${VERSION}-1-x86_64.pkg.tar.zst"
fi

sed \
  -e "s/^pkgver=.*/pkgver=${ARCH_PKGVER}/" \
  -e "s/borgor-browser-\${pkgver}-linux-x86_64/borgor-browser-${VERSION}-linux-x86_64/g" \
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
  bundle_gst_plugins "${APPDIR}/usr/bin/gstreamer-1.0"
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
