#!/usr/bin/env python3
from pathlib import Path
from PIL import Image, ImageDraw

root = Path(__file__).resolve().parent
svg = '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" role="img" aria-label="Falcon"><rect x="100" y="100" width="824" height="824" rx="180" fill="#f7f5f1"/><path d="M300 240H725V340H410V465H670V565H410V784H300Z" fill="#171613"/></svg>\n'''
(root / 'icon.svg').write_text(svg, encoding='utf-8', newline='\n')
image = Image.new('RGBA', (1024, 1024))
draw = ImageDraw.Draw(image)
draw.rounded_rectangle((100, 100, 924, 924), radius=180, fill='#f7f5f1')
draw.polygon([(300, 240), (725, 240), (725, 340), (410, 340), (410, 465), (670, 465), (670, 565), (410, 565), (410, 784), (300, 784)], fill='#171613')
image.save(root / 'Falcon.icns')
