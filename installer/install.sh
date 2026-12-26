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
base_url="https://github.com/cryptypus/Voicelink/releases/latest/download"
curl -fsSL "$base_url/$asset" -o "$stage/$asset"
if curl -fsSL "$base_url/SHA256SUMS.txt" -o "$stage/SHA256SUMS.txt" 2>/dev/null; then
  expected="$(awk -v f="$asset" '$2 == f || $2 == "*" f { print $1; exit }' "$stage/SHA256SUMS.txt")"
  if [ -n "$expected" ]; then
    if command -v sha256sum >/dev/null 2>&1; then
      actual="$(sha256sum "$stage/$asset" | awk '{print $1}')"
    elif command -v shasum >/dev/null 2>&1; then
      actual="$(shasum -a 256 "$stage/$asset" | awk '{print $1}')"
    else
      actual=""
    fi
    if [ -n "$actual" ] && [ "$actual" != "$expected" ]; then
      echo "SHA-256 verification failed for $asset!" >&2
      exit 1
    fi
  fi
fi
tar -xzf "$stage/$asset" -C "$stage" voicelink
chmod 755 "$stage/voicelink"
mv -f "$stage/voicelink" "$install_dir/voicelink"
echo "Installed $install_dir/voicelink"
if [[ ":${PATH}:" != *":${install_dir}:"* ]]; then
  echo "Add $install_dir to your PATH to run voicelink from anywhere."
fi
