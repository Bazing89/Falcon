#!/bin/bash
set -euo pipefail
package=${1:?Pass the path to the unpacked Falcon folder}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R "$package/share/kicad/demos/pic_programmer" "$work/"
icds=(/usr/share/vulkan/icd.d/lvp_icd*.json)
export VK_ICD_FILENAMES=${VK_ICD_FILENAMES:-${icds[0]}} WGPU_BACKEND=vulkan
run() {
    xvfb-run -a "$package/bin/falcon-app" --smoke "$work/pic_programmer/pic_programmer.kicad_pro" "$@"
}
if run --smoke-out "$package/../smoke.json" && run --smoke-first-run --smoke-out "$package/../smoke-first-run.json"; then
    echo "Linux smoke passed"
else
    echo "Linux smoke failed" >&2
    exit 1
fi
