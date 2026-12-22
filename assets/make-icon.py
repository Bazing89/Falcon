#!/usr/bin/env python3
from pathlib import Path
from PIL import Image, ImageDraw

root = Path(__file__).resolve().parent
svg = '''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" role="img" aria-label="Falcon"><rect x="64" y="64" width="896" height="896" rx="202" fill="#171613"/><path d="M290 254H760L674 352H408V463H637L554 557H408V770H290Z" fill="#f7f5f1"/><circle cx="689" cy="510" r="29" fill="#d7965b"/></svg>\n'''
(root / 'icon.svg').write_text(svg, encoding='utf-8', newline='\n')
image = Image.new('RGBA', (1024, 1024))
draw = ImageDraw.Draw(image)
draw.rounded_rectangle((64, 64, 960, 960), radius=202, fill='#171613')
draw.polygon([(290, 254), (760, 254), (674, 352), (408, 352), (408, 463), (637, 463), (554, 557), (408, 557), (408, 770), (290, 770)], fill='#f7f5f1')
draw.ellipse((660, 481, 718, 539), fill='#d7965b')
image.save(root / 'Falcon.png')
image.save(root / 'Falcon.ico', sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
image.save(root / 'Falcon.icns')
