#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="${SCRIPT_DIR}/borgor-browser"
DESKTOP_SRC="${SCRIPT_DIR}/borgor-browser.desktop"
ICON_SRC="${SCRIPT_DIR}/borgor-browser.svg"

if [[ ! -f "${BIN_SRC}" && -f "${SCRIPT_DIR}/../target/release/borgor-browser" ]]; then
  BIN_SRC="${SCRIPT_DIR}/../target/release/borgor-browser"
  DESKTOP_SRC="${SCRIPT_DIR}/../packaging/borgor-browser.desktop"
  ICON_SRC="${SCRIPT_DIR}/../packaging/borgor-browser.svg"
fi

if [[ ! -f "${BIN_SRC}" ]]; then
  echo "Error: could not find borgor-browser binary next to install.sh." >&2
  exit 1
fi

MODE="${1:-}"
if [[ "${MODE}" == "--system" || "${EUID:-$(id -u)}" -eq 0 ]]; then
  PREFIX="/usr/local"
elif [[ "${MODE}" == "--user" || -z "${MODE}" ]]; then
  PREFIX="${HOME}/.local"
else
  echo "Usage: $0 [--user|--system]" >&2
  exit 1
fi

BIN_DIR="${PREFIX}/bin"
APP_DIR="${PREFIX}/share/applications"
ICON_DIR="${PREFIX}/share/icons/hicolor/scalable/apps"

mkdir -p "${BIN_DIR}" "${APP_DIR}" "${ICON_DIR}"
install -m 0755 "${BIN_SRC}" "${BIN_DIR}/borgor-browser"
if [[ -d "${SCRIPT_DIR}/gstreamer-1.0" ]]; then
  rm -rf "${BIN_DIR}/gstreamer-1.0"
  cp -a "${SCRIPT_DIR}/gstreamer-1.0" "${BIN_DIR}/gstreamer-1.0"
fi
install -m 0644 "${DESKTOP_SRC}" "${APP_DIR}/borgor-browser.desktop"
install -m 0644 "${ICON_SRC}" "${ICON_DIR}/borgor-browser.svg"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APP_DIR}" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${PREFIX}/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Installed Borgor Browser to ${BIN_DIR}/borgor-browser"
if [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo "Note: add ${BIN_DIR} to your PATH if it is not already present."
fi
