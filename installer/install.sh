#!/usr/bin/env bash
set -euo pipefail

case "$(uname -s)/$(uname -m)" in
  Darwin/arm64) asset=voicelink-macos-arm64.tar.gz ;;
  Darwin/x86_64) asset=voicelink-macos-x64.tar.gz ;;
  Linux/x86_64) asset=voicelink-linux-x64.tar.gz ;;
  *) echo "No prebuilt VoiceLink for $(uname -sm). See the README for source build instructions." >&2; exit 1 ;;
esac

install_dir="${HOME}/.local/bin"
mkdir -p "$install_dir"
# Stage alongside the destination so replacement is atomic after extraction.
stage="$(mktemp -d "$install_dir/.voicelink.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
curl -fsSL "https://github.com/cryptypus/Voicelink/releases/latest/download/$asset" -o "$stage/release.tar.gz"
tar -xzf "$stage/release.tar.gz" -C "$stage" voicelink
chmod 755 "$stage/voicelink"
mv -f "$stage/voicelink" "$install_dir/voicelink"
echo "Installed $install_dir/voicelink"
if [[ ":${PATH}:" != *":${install_dir}:"* ]]; then
  echo "Add $install_dir to your PATH to run voicelink from anywhere."
fi
