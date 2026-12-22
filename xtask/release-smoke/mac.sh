#!/bin/bash
set -euo pipefail
package=${1:?Pass the path to Falcon.app}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R "$package/Contents/SharedSupport/demos/pic_programmer" "$work/"
run() {
    launchctl asuser "$(id -u)" "$package/Contents/MacOS/falcon-app" --smoke "$work/pic_programmer/pic_programmer.kicad_pro" "$@"
}
if run --smoke-out "$package/../smoke.json" && run --smoke-first-run --smoke-out "$package/../smoke-first-run.json"; then
    echo "macOS smoke passed"
else
    echo "macOS smoke failed" >&2
    exit 1
fi
