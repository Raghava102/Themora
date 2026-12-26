#!/usr/bin/env python3
"""Check every theme: required fields, colours, and that every listed file exists."""
import json, os, re, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HEX = re.compile(r'^#[0-9a-fA-F]{6}$')
def key(p, c): return c if not p else p + c.capitalize()
TERM = ['background', 'foreground'] + [key(p, c) for p in ('', 'bright') for c in
        ('black', 'red', 'green', 'yellow', 'blue', 'purple', 'cyan', 'white')]
bad = []
index = json.load(open(os.path.join(ROOT, 'themes', 'index.json')))['themes']
ids = {t['id'] for t in index}
folders = {d for d in os.listdir(os.path.join(ROOT, 'themes')) if os.path.isdir(os.path.join(ROOT, 'themes', d))}
for d in sorted(folders ^ ids):
    bad.append(f'{d}: in index.json or themes/ but not both')
for tid in sorted(ids & folders):
    base = os.path.join(ROOT, 'themes', tid)
    try:
        t = json.load(open(os.path.join(base, 'theme.json')))
    except Exception as e:
        bad.append(f'{tid}: theme.json: {e}'); continue
    if t.get('id') != tid: bad.append(f'{tid}: id does not match folder')
    if t.get('mode') not in ('dark', 'light'): bad.append(f'{tid}: mode must be dark or light')
    for k in ('accent', 'background', 'surface', 'text', 'muted'):
        if not HEX.match(t.get('colors', {}).get(k, '')): bad.append(f'{tid}: colors.{k}')
    for k in TERM:
        if not HEX.match(t.get('terminal', {}).get(k, '')): bad.append(f'{tid}: terminal.{k}')
    walls = t.get('wallpapers') or []
    if not walls: bad.append(f'{tid}: no wallpapers')
    for w in walls + ['card.jpg']:
        if not os.path.isfile(os.path.join(base, w)): bad.append(f'{tid}: missing {w}')
print('\n'.join(bad) or f'All {len(ids)} themes are fine.')
sys.exit(1 if bad else 0)
