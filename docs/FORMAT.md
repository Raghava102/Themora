# Theme format

Each theme is a folder in `themes/` with:

| File | What it is |
|---|---|
| `theme.json` | The colours, terminal colours and time-of-day sky |
| `wallpapers/*.webp` | Seven wallpapers |
| `card.jpg` | A 640×360 preview card |
| `preview.jpg` | All seven wallpapers on one sheet |

## theme.json

```json
{
  "id": "nord",
  "name": "Nord",
  "mode": "dark",
  "group": "classic",
  "colors": {
    "accent": "#81a1c1",
    "background": "#2e3440",
    "surface": "#3b4252",
    "text": "#d8dee9",
    "muted": "#667080"
  },
  "terminal": { "background": "...", "foreground": "...", "black": "...", "brightBlack": "..." },
  "sky": { "sun": "...", "sunLow": "...", "keys": [ ... ] },
  "wallpapers": ["wallpapers/01-norway.webp", "..."]
}
```

- **colors.** `accent` is for buttons, links and highlights; `background` is window
  backgrounds; `surface` is title bars, side bars and cards; `text` and `muted` are the
  main and secondary text.
- **terminal.** The 16 ANSI colours plus background and foreground, named the way
  Windows Terminal names them.
- **sky.** Optional. A live sunrise-to-night wallpaper: each key is a time of day
  (`hour`, 0–24) with a five-stop `sky` gradient (top to horizon), three `hills` colours
  (near to far), the `light` colour, `stars` (0–1) and the `haze` colour. Apps blend
  between the two keys around the current time.
- **group.** `udaya` (originals), `place`, `classic` or `field` (themes for a kind of work).

`schema/theme.schema.json` checks a theme, and `python3 tools/check.py` checks them all.
