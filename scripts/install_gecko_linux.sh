#!/usr/bin/env bash
set -euo pipefail

INSTALL_ROOT="${HOME}/.local/share/borgor-browser"
ARCHIVE_PATH="${INSTALL_ROOT}/firefox.tar.xz"
URL="https://download.mozilla.org/?product=firefox-latest-ssl&os=linux64&lang=en-US"

mkdir -p "${INSTALL_ROOT}"

echo ":: Downloading official Mozilla Firefox (Gecko engine) for Linux x86_64..."
if command -v curl >/dev/null 2>&1; then
  curl -fL "${URL}" -o "${ARCHIVE_PATH}"
elif command -v wget >/dev/null 2>&1; then
  wget -O "${ARCHIVE_PATH}" "${URL}"
else
  echo "Error: curl or wget is required to download Firefox." >&2
  exit 1
fi

echo ":: Extracting Gecko runtime to ${INSTALL_ROOT}/firefox..."
rm -rf "${INSTALL_ROOT}/firefox"
tar -xf "${ARCHIVE_PATH}" -C "${INSTALL_ROOT}"
rm -f "${ARCHIVE_PATH}"

if [ ! -x "${INSTALL_ROOT}/firefox/firefox" ]; then
  echo "Error: expected executable not found at ${INSTALL_ROOT}/firefox/firefox" >&2
  exit 1
fi

echo ":: Installed Gecko binary:"
"${INSTALL_ROOT}/firefox/firefox" --version
echo ":: Run: cargo run --release"
