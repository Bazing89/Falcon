#!/usr/bin/env python3
"""Score a Claude Code stream-json run and the independent DRC report."""
import json
import sys
from pathlib import Path

root = Path(sys.argv[1])
job = sys.argv[2]
shell, errors = {'j1': (20, 8), 'j2': (0, 1), 'j3': (17, 1)}[job]
calls, results, final = {}, {}, {}
with (root / 'transcript.jsonl').open(encoding='utf-8') as stream:
    for line in stream:
        if not line.strip():
            continue
        event = json.loads(line)
        if event['type'] == 'result':
            final = event
        blocks = event.get('message', {}).get('content', [])
        if not isinstance(blocks, list):
            continue
        for block in blocks:
            if block['type'] == 'tool_use':
                calls[block['id']] = block['name']
            elif block['type'] == 'tool_result':
                body = block.get('content', '')
                if isinstance(body, list):
                    body = '\n'.join(part.get('text', '') for part in body)
                low = str(body)[:400].lower()
                results[block['tool_use_id']] = bool(block.get('is_error') or '"error"' in low or low.startswith('error') or 'refused' in low)

work = root / 'work'
def present(pattern):
    return [p for p in work.glob(pattern) if p.is_file() and p.stat().st_size]

if job == 'j1':
    files = all(present('sensor-node.kicad_' + ext) for ext in ('pro', 'pcb', 'sch'))
    files = files and (present('fab/**/*.gbr') or present('fab/**/*.gtl')) and present('fab/**/*.drl') and len(present('fab/**/*.csv')) >= 2
elif job == 'j2':
    files = present('pic_programmer.kicad_pcb') and (work / 'pic_programmer.kicad_pcb').read_bytes() != (root / 'seed/pic_programmer.kicad_pcb').read_bytes()
else:
    files = present('review.md') and len([p for p in present('*.png') if not (root / 'seed' / p.name).exists()]) >= 3
    files = files and all((work / p.relative_to(root / 'seed')).is_file() and (work / p.relative_to(root / 'seed')).read_bytes() == p.read_bytes() for p in (root / 'seed').rglob('*.kicad_*'))
finished = bool(files and (root / 'exit').read_text().strip() == '0' and final.get('subtype') == 'success' and not final.get('is_error') and final.get('result', '').strip())
clean = False
if (root / 'drc-exit').read_text().strip() == '0' and (root / 'drc.json').is_file():
    drc = json.loads((root / 'drc.json').read_text(encoding='utf-8'))
    clean = drc.get('unconnected_items') == [] and not any(v['severity'] == 'error' for v in drc['violations'])
falcon = sum(name.startswith('mcp__falcon__') for name in calls.values())
other = len(calls) - falcon
failed = sum(results.get(call, True) for call in calls)
passed = finished and clean and other <= 1.25 * shell and failed <= 1.25 * errors
print(json.dumps(dict(job=job, finished=finished, kicad_clean=clean, tool_calls=len(calls),
                      falcon_calls=falcon, shell_calls=other, tool_errors=failed,
                      seconds=final.get('duration_ms', 0) / 1000, cost=final.get('total_cost_usd'), passed=passed)))
sys.exit(0 if passed else 1)
