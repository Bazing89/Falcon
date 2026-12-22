#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
art=$(mktemp -d)
trap 'rm -rf "$art"' EXIT
xmllint --xpath '/*/*' "$here/../../../site/public/brand/wordmark-banner.svg" > "$art/wordmark"
sed "/<!-- wordmark -->/r $art/wordmark" "$here/background.svg" > "$art/install.svg"
sips -s format png "$art/install.svg" --out "$art/install@2x.png"
sips -Z 680 "$art/install@2x.png" --out "$art/install.png"
uvx --from dmgbuild==2.0.0 dmgbuild -s "$here/settings.py" \
  -D "app=$1" -D "background=$art/install.png" Falcon "$2"
