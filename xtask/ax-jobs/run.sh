#!/usr/bin/env bash
set -euo pipefail
umask 077
here=$(cd "$(dirname "$0")" && pwd)
case ${1:-} in
  j1) family=design ;;
  j2) family=route ;;
  j3) family=review ;;
  *) echo "usage: run.sh j1|j2|j3 [--live]" >&2; exit 2 ;;
esac
job=$1
mode=${2:---dry}
[[ $# -le 2 && ($mode == --dry || $mode == --live) ]] || exit 2
seed=${SEED:-$RANDOM}
[[ $seed =~ ^[0-9]+$ ]] || exit 2
cd "$here/../.."
case "$(uname -s)" in
    MINGW*|MSYS*) python=python ;;
    *) python=python3 ;;
esac
r=$(mktemp -d "${TMPDIR:-${TMP:-/tmp}}/falcon-$job.XXXXXXXX")
r=$(cd "$r" && pwd)
echo "Run directory $r" >&2
export KELVIN_KICAD_CONFIG="$r/kicad-config"
mkdir -p "$KELVIN_KICAD_CONFIG"
"${XTASK:-xtask}" bench-agent make "$family" --variant frozen --seed "$seed" "$r" >&2
"$python" - "$here/$job/prompt.txt" "$seed" > "$r/prompt.txt" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1])
text = path.read_text()
variant = int(sys.argv[2]) % 3
if path.parent.name == 'j1' and variant:
    mcu, sensor, power = [
        ('ESP32-S3-WROOM-1', 'BME280', 'Micro USB-B receptacle (power only)'),
        ('ESP32-WROOM-32', 'HDC1080', 'two-pin 5 V power header'),
    ][variant - 1]
    text = text.replace('ESP32-C3 module (ESP32-C3-MINI-1 or WROOM-02, whichever the stock library has)', mcu + ' module')
    text = text.replace('SHT3x or similar from the stock library', sensor)
    text = text.replace('USB-C receptacle (power only, with the two 5.1 k CC pull-downs)', power)
print(text, end='')
PY
if [[ $mode != --live ]]; then
    echo "Dry run $job seed $seed. Would run claude-sonnet-5-5 in $r/work with $r/prompt.txt"
    exit 0
fi
[[ -z ${CI:-} && -x /c/falcon-build/kcli && -f /c/falcon-build/user-files-check ]] || { echo "Live jobs require the private PC wrapper outside CI" >&2; exit 2; }
binary=$(command -v "${FALCON:-falcon}")
export CLAUDE_CONFIG_DIR="$r/client/.claude" KICAD_CONFIG_HOME="$r/client/kicad" KICAD_CACHE_HOME="$r/client/cache"
mkdir -p "$CLAUDE_CONFIG_DIR" "$KICAD_CONFIG_HOME" "$KICAD_CACHE_HOME" "$r/bin"
"$binary" ax setup --install claude-code > "$r/setup.log" 2>&1
"$python" - "$CLAUDE_CONFIG_DIR/.claude.json" > "$r/mcp.json" <<'PY'
import json, sys
with open(sys.argv[1]) as f:
    json.dump({'mcpServers': {'falcon': json.load(f)['mcpServers']['falcon']}}, sys.stdout)
PY
printf '#!/bin/sh\nexec "%s" "$@"\n' "$binary" > "$r/bin/falcon"
chmod +x "$r/bin/falcon"
export PATH="$r/bin:$PATH" CLAUDE_CODE_DISABLE_AUTO_MEMORY=1 CLAUDE_CODE_DISABLE_BUNDLED_SKILLS=1
cd "$r/work"
status=0
timeout 3000 claude -p --model claude-sonnet-5-5 --output-format stream-json --verbose \
  --strict-mcp-config --mcp-config "$r/mcp.json" --no-session-persistence --max-budget-usd 12 \
  --setting-sources project --tools "Bash,Read,Write,Edit" < "$r/prompt.txt" > "$r/transcript.jsonl" 2> "$r/stderr.txt" || status=$?
echo "$status" > "$r/exit"
case $job in
    j1) board=sensor-node ;;
    j2) board=pic_programmer ;;
    j3) board=CM5_MINIMA_3 ;;
esac
drc=0
timeout 120 /c/falcon-build/kcli pcb drc --format json -o "$r/drc.json" "$board.kicad_pcb" >&2 || drc=$?
sh /c/falcon-build/user-files-check >&2
echo "$drc" > "$r/drc-exit"
"$python" "$here/analyze.py" "$r" "$job"
