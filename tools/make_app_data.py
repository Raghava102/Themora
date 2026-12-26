#!/usr/bin/env python3
"""Build app/ui/data from themes/: one themes.json for the app, and a small
preview picture per theme. Run it after changing any theme."""
import json, os, sys
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, 'app', 'ui', 'data')
os.makedirs(os.path.join(OUT, 'cards'), exist_ok=True)
index = json.load(open(os.path.join(ROOT, 'themes', 'index.json')))['themes']
themes = []
for t in index:
    d = json.load(open(os.path.join(ROOT, 'themes', t['id'], 'theme.json')))
    d.pop('$schema', None)
    themes.append(d)
    card = os.path.join(OUT, 'cards', t['id'] + '.jpg')
    if not os.path.exists(card) or '--force' in sys.argv:
        im = Image.open(os.path.join(ROOT, 'themes', t['id'], d['wallpapers'][0])).convert('RGB')
        W, H = 640, 360
        s = max(W / im.width, H / im.height)
        im = im.resize((round(im.width * s) + 1, round(im.height * s) + 1), Image.LANCZOS)
        l, u = (im.width - W) // 2, (im.height - H) // 2
        im.crop((l, u, l + W, u + H)).save(card, quality=80)
json.dump(themes, open(os.path.join(OUT, 'themes.json'), 'w'), ensure_ascii=False, separators=(',', ':'))
print(len(themes), 'themes written to app/ui/data')
