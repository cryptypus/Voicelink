#!/usr/bin/env bash
set -euo pipefail

# One-line installer for macOS & Linux:
#   curl -fsSL https://raw.githubusercontent.com/cryptypus/Voicelink/main/installer/install.sh | bash
REPO="cryptypus/Voicelink"
INSTALL_DIR="${HOME}/.local/bin"
mkdir -p "${INSTALL_DIR}"

OS="$(uname -s)"
if [[ "${OS}" == "Darwin" ]]; then
  ASSET="voicelink-macos-arm64.tar.gz"
else
  ASSET="voicelink-linux-x64.tar.gz"
fi

URL="https://github.com/${REPO}/releases/latest/download/${ASSET}"
TMP_TAR="$(mktemp)"
echo "Downloading latest VoiceLink from ${URL}..."
if curl -fsSL "${URL}" -o "${TMP_TAR}"; then
  tar -xzf "${TMP_TAR}" -C "${INSTALL_DIR}" voicelink
  rm -f "${TMP_TAR}"
  chmod +x "${INSTALL_DIR}/voicelink"
  echo "[OK] Installed voicelink to ${INSTALL_DIR}/voicelink"
else
  rm -f "${TMP_TAR}"
  echo "Prebuilt asset unavailable; falling back to local Cargo build..."
  cargo build --release
  cp target/release/voicelink "${INSTALL_DIR}/voicelink"
  chmod +x "${INSTALL_DIR}/voicelink"
fi

if [[ ":${PATH}:" != *":${INSTALL_DIR}:"* ]]; then
  echo "Add ${INSTALL_DIR} to your PATH to run 'voicelink' from anywhere."
fi
