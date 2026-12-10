#!/usr/bin/env python3
"""Builds hxgo's media set: icons, the frameless mark, the wordmark, splash screens, PNGs, ICO.

hxgo shares helide's mark (from helide-rs media/build.py) and has its own wordmark, drawn the way
helide's welcome screen draws HELIDE. paper is the main set (helide-web's theme); rose is the
second one, the colours hxgo started with.

Run from anywhere: python3 media/build.py. Needs rsvg-convert and ImageMagick (magick).
Every output is committed, so nothing else needs these tools.
"""

from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
PUBLIC = REPO / "web" / "public"

# helide's mark: Helix's helix glyph, turned 45 degrees. Path in a 24x24 box.
MARK = (
    "M16.75 11.482V1h2.5v3.75H23v2.5h-3.75v5.268l-.366.366l-6 6l-.366.366H8.5v-2.5h2.982"
    "l1.75-1.75L9 10.768l-1.75 1.75V23h-2.5v-3.75H1v-2.5h3.75v-5.268l.366-.366l6-6l.366-.366"
    "H15.5v2.5h-2.982L10.768 9L15 13.232z"
)

# bg: the app background. ink: the mark and the wordmark's blocks. muted: the wordmark's lines.
THEMES = {
    "paper": {"bg": "#f8f1e3", "ink": "#9a3b26", "muted": "#9c9183"},
    "rose": {"bg": "#2A0E1A", "ink": "#D392A7", "muted": "#72314A"},
}
# The paper wordmark for dark backgrounds (the README in dark mode).
PAPER_ON_DARK = {"ink": "#f8f1e3", "muted": "#6f665a"}

WORDMARK = [
    "██╗  ██╗██╗  ██╗ ██████╗  ██████╗",
    "██║  ██║╚██╗██╔╝██╔════╝ ██╔═══██╗",
    "███████║ ╚███╔╝ ██║  ███╗██║   ██║",
    "██╔══██║ ██╔██╗ ██║   ██║██║   ██║",
    "██║  ██║██╔╝ ██╗╚██████╔╝╚██████╔╝",
    "╚═╝  ╚═╝╚═╝  ╚═╝ ╚═════╝  ╚═════╝",
]
CELL_W, CELL_H = 12, 24
LINE, GAP = 1.6, 2.6

# iPhone launch screens, as web/index.html lists them.
SPLASH = [
    (750, 1334), (828, 1792), (1080, 2340), (1125, 2436), (1170, 2532), (1179, 2556), (1206, 2622),
    (1242, 2208), (1242, 2688), (1260, 2736), (1284, 2778), (1290, 2796), (1320, 2868),
]
PNG_SIZES = [16, 32, 48, 180, 192, 512, 1024]
ICO_SIZES = [16, 32, 48]


def mark_group(ink: str, cx: float, cy: float, scale: float) -> str:
    return (
        f'  <g transform="translate({cx}, {cy}) rotate(-45) scale({scale})">\n'
        f'    <path fill="{ink}" fill-rule="evenodd" clip-rule="evenodd" '
        f'transform="translate(-12, -12)" d="{MARK}"/>\n'
        "  </g>\n"
    )


def icon(c: dict, kind: str) -> str:
    """framed: favicons and small sizes. mark: full-bleed, for places that round the corners
    themselves (the iOS home screen). maskable: the mark inside Android's safe zone."""
    border = (
        f'  <rect x="12" y="12" width="488" height="488" fill="none" stroke="{c["ink"]}" '
        'stroke-width="24"/>\n'
        if kind == "framed"
        else ""
    )
    scale = {"framed": 16, "mark": 15, "maskable": 11}[kind]
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" role="img">\n'
        "  <title>hxgo</title>\n"
        f'  <rect width="512" height="512" fill="{c["bg"]}"/>\n'
        f"{border}{mark_group(c['ink'], 256, 256, scale)}"
        "</svg>\n"
    )


BOX = {"═": "h", "║": "v", "╗": (-1, 1), "╔": (1, 1), "╝": (-1, -1), "╚": (1, -1)}


def box_paths(char: str, x: float, y: float) -> list[str]:
    cx, cy = x + CELL_W / 2, y + CELL_H / 2
    kind = BOX[char]
    if kind == "h":
        return [f"M{x} {cy - GAP}H{x + CELL_W}", f"M{x} {cy + GAP}H{x + CELL_W}"]
    if kind == "v":
        return [f"M{cx - GAP} {y}V{y + CELL_H}", f"M{cx + GAP} {y}V{y + CELL_H}"]
    h, v = kind
    edge_x, edge_y = cx + h * CELL_W / 2, cy + v * CELL_H / 2
    paths = []
    for side in (-1, 1):
        turn_x, turn_y = cx - side * h * GAP, cy - side * v * GAP
        paths.append(f"M{edge_x} {turn_y}H{turn_x}V{edge_y}")
    return paths


PAD = 4
WM_W = max(len(line) for line in WORDMARK) * CELL_W + 2 * PAD
WM_H = len(WORDMARK) * CELL_H + 2 * PAD


def wordmark_paths(ink: str, muted: str) -> str:
    blocks, lines = [], []
    for row, text in enumerate(WORDMARK):
        for col, char in enumerate(text):
            x, y = PAD + col * CELL_W, PAD + row * CELL_H
            if char == "█":
                blocks.append(f"M{x} {y}h{CELL_W}v{CELL_H}h-{CELL_W}z")
            elif char in BOX:
                lines.extend(box_paths(char, x, y))
    return (
        f'  <path fill="none" stroke="{muted}" stroke-width="{LINE}" stroke-linecap="square" '
        f'd="{"".join(lines)}"/>\n'
        f'  <path fill="{ink}" d="{"".join(blocks)}"/>\n'
    )


def wordmark(ink: str, muted: str) -> str:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WM_W} {WM_H}" role="img">\n'
        "  <title>hxgo</title>\n"
        f"{wordmark_paths(ink, muted)}"
        "</svg>\n"
    )


def splash(c: dict, w: int, h: int) -> str:
    """The launch screen: the mark over the wordmark, like the in-app start screen."""
    mark = w * 0.2
    word_w = w * 0.34
    word_h = word_w * WM_H / WM_W
    gap = w * 0.05
    top = (h - (mark + gap + word_h)) / 2
    s = word_w / WM_W
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">\n'
        f'  <rect width="{w}" height="{h}" fill="{c["bg"]}"/>\n'
        f"{mark_group(c['ink'], w / 2, top + mark / 2, mark / 24 * 0.92)}"
        f'  <g transform="translate({(w - word_w) / 2}, {top + mark + gap}) scale({s})">\n'
        f"{wordmark_paths(c['ink'], c['muted'])}"
        "  </g>\n"
        "</svg>\n"
    )


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def render(svg: Path, out: Path, w: int, h: int | None = None) -> None:
    out.parent.mkdir(parents=True, exist_ok=True)
    cmd = ["rsvg-convert", "-w", str(w)]
    if h:
        cmd += ["-h", str(h)]
    subprocess.run([*cmd, str(svg), "-o", str(out)], check=True)


def main() -> None:
    svg_dir, png_dir = HERE / "svg", HERE / "png"
    for name, c in THEMES.items():
        suffix = "" if name == "paper" else f"-{name}"
        for kind in ("framed", "mark", "maskable"):
            stem = f"hxgo{suffix}" if kind == "framed" else f"hxgo{suffix}-{kind}"
            svg = svg_dir / f"{stem}.svg"
            write(svg, icon(c, kind))
            sizes = {"framed": PNG_SIZES, "mark": [180, 192, 512, 1024], "maskable": [192, 512]}[kind]
            for size in sizes:
                render(svg, png_dir / f"{stem}-{size}.png", size, size)
        write(svg_dir / f"hxgo{suffix}-wordmark.svg", wordmark(c["ink"], c["muted"]))
        subprocess.run(
            ["magick", *(str(png_dir / f"hxgo{suffix}-{s}.png") for s in ICO_SIZES),
             str(HERE / f"hxgo{suffix}.ico")],
            check=True,
        )
    write(svg_dir / "hxgo-wordmark-dark.svg", wordmark(**PAPER_ON_DARK))
    render(svg_dir / "hxgo-wordmark.svg", png_dir / "hxgo-wordmark.png", 816)

    # Launch screens: paper only. iOS shows them before the page runs, so they can't follow
    # the chosen theme.
    splash_dir = PUBLIC / "splash"
    tmp = HERE / ".splash.svg"
    for w, h in SPLASH:
        write(tmp, splash(THEMES["paper"], w, h))
        render(tmp, splash_dir / f"splash-{w}x{h}.png", w, h)
    tmp.unlink()

    # Copies where the web app expects them. The home-screen icons are paper; the start screen
    # and the footer pick the mark and wordmark of the chosen theme.
    icons = PUBLIC / "icons"
    icons.mkdir(parents=True, exist_ok=True)
    copies = [
        (svg_dir / "hxgo.svg", icons / "favicon.svg"),
        (HERE / "hxgo.ico", icons / "favicon.ico"),
        (png_dir / "hxgo-16.png", icons / "favicon-16.png"),
        (png_dir / "hxgo-32.png", icons / "favicon-32.png"),
        (png_dir / "hxgo-48.png", icons / "favicon-48.png"),
        (png_dir / "hxgo-mark-180.png", icons / "apple-touch-icon.png"),
        (svg_dir / "hxgo-mark.svg", icons / "icon.svg"),
        (png_dir / "hxgo-mark-192.png", icons / "icon-192.png"),
        (png_dir / "hxgo-mark-512.png", icons / "icon-512.png"),
        (png_dir / "hxgo-mark-1024.png", icons / "icon-1024.png"),
        (svg_dir / "hxgo-maskable.svg", icons / "icon-maskable.svg"),
        (png_dir / "hxgo-maskable-192.png", icons / "icon-maskable-192.png"),
        (png_dir / "hxgo-maskable-512.png", icons / "icon-maskable-512.png"),
    ]
    for name in THEMES:
        suffix = "" if name == "paper" else f"-{name}"
        copies.append((svg_dir / f"hxgo{suffix}-mark.svg", icons / f"mark-{name}.svg"))
        copies.append((svg_dir / f"hxgo{suffix}-wordmark.svg", PUBLIC / "wordmark" / f"{name}.svg"))
    for src, dst in copies:
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(src, dst)


if __name__ == "__main__":
    main()
