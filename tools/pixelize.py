# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow", "numpy", "scipy"]
# ///
"""Turn AI-generated art (tools/art/raw/*.png) into game-ready pixel art.

Usage (from repo root):
  uv run tools/pixelize.py bg     <in> <out> [--size 512x384] [--colors 64]
  uv run tools/pixelize.py sprite <in> <out> --height H [--colors 48]
  uv run tools/pixelize.py sheet  <in> <out> --grid RxC --height H [--cell WxH] [--colors 32]
  uv run tools/pixelize.py split  <in> <out1,out2,...> --grid RxC --height H [--colors 32]

bg:     center-crop to the target aspect, box-downscale, quantize.
sprite: key out the magenta background, crop, downscale to a height, quantize.
sheet:  key out magenta, find R*C frames, scale them all by one factor (tallest
        frame -> H), align each frame by head centre (x) and lowest pixel (y),
        and pack them into a uniform R x C grid. Frame size is written to stdout.
split:  like sheet, but saves each frame as its own trimmed file.
"""

import argparse
import sys

import numpy as np
from PIL import Image
from scipy import ndimage


def key_magenta(img: Image.Image) -> Image.Image:
    a = np.array(img.convert("RGB")).astype(int)
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    pure = (r > 215) & (b > 215) & (g < 70)
    near = (r > 170) & (b > 170) & (g < 120) & (abs(r - b) < 90)
    # Loose magenta only counts at the edge of the pure background (anti-aliased
    # fringe), so lilac/purple clothing inside the figure is kept.
    bg = pure | (near & ndimage.binary_dilation(pure, iterations=3))
    fg = ndimage.binary_opening(~bg, iterations=1)
    # Bleed foreground colours into the background so downscaling has no magenta fringe.
    _, idx = ndimage.distance_transform_edt(~fg, return_indices=True)
    rgb = np.array(img.convert("RGB"))[idx[0], idx[1]]
    alpha = np.where(fg, 255, 0).astype(np.uint8)
    return Image.fromarray(np.dstack([rgb, alpha]), "RGBA")


def quantize(img: Image.Image, colors: int) -> Image.Image:
    if img.mode == "RGBA":
        alpha = img.split()[3].point(lambda v: 255 if v >= 128 else 0)
        q = img.convert("RGB").quantize(colors, method=Image.Quantize.MEDIANCUT)
        out = q.convert("RGBA")
        out.putalpha(alpha)
        return out
    return img.convert("RGB").quantize(colors, method=Image.Quantize.MEDIANCUT).convert("RGB")


def bbox(alpha: np.ndarray):
    ys, xs = np.nonzero(alpha)
    return xs.min(), ys.min(), xs.max() + 1, ys.max() + 1


def find_frames(keyed: Image.Image, rows: int, cols: int):
    """Return frame boxes (x0, y0, x1, y1) in reading order."""
    alpha = np.array(keyed.split()[3]) > 0
    h, w = alpha.shape
    lab, n = ndimage.label(ndimage.binary_dilation(alpha, iterations=max(4, w // 150)))
    boxes = []
    for s in ndimage.find_objects(lab):
        if (s[0].stop - s[0].start) * (s[1].stop - s[1].start) > (w * h) / (rows * cols * 40):
            boxes.append((s[1].start, s[0].start, s[1].stop, s[0].stop))
    if len(boxes) == rows * cols:
        boxes.sort(key=lambda b: (b[1] + b[3]) / 2)
        ordered = []
        for r in range(rows):
            ordered += sorted(boxes[r * cols : (r + 1) * cols], key=lambda b: b[0])
        return ordered
    print(f"note: found {len(boxes)} blobs, expected {rows * cols}; using fixed grid", file=sys.stderr)
    cw, ch = w / cols, h / rows
    out = []
    for r in range(rows):
        for c in range(cols):
            x0, y0 = int(c * cw), int(r * ch)
            sub = alpha[y0 : int(y0 + ch), x0 : int(x0 + cw)]
            bx0, by0, bx1, by1 = bbox(sub)
            out.append((x0 + bx0, y0 + by0, x0 + bx1, y0 + by1))
    return out


def scaled_frames(keyed, boxes, height):
    tallest = max(b[3] - b[1] for b in boxes)
    k = height / tallest
    frames = []
    for x0, y0, x1, y1 in boxes:
        crop = keyed.crop((x0, y0, x1, y1))
        alpha = np.array(crop.split()[3]) > 0
        top = alpha[: max(1, int(alpha.shape[0] * 0.3))]
        head_x = np.nonzero(top)[1].mean() if top.any() else alpha.shape[1] / 2
        size = (max(1, round(crop.width * k)), max(1, round(crop.height * k)))
        frames.append((crop.resize(size, Image.BOX), head_x * k))
    return frames


def cmd_bg(args):
    img = Image.open(args.input).convert("RGB")
    tw, th = map(int, args.size.split("x"))
    target = tw / th
    w, h = img.size
    if w / h > target:
        nw = round(h * target)
        img = img.crop(((w - nw) // 2, 0, (w - nw) // 2 + nw, h))
    else:
        nh = round(w / target)
        img = img.crop((0, (h - nh) // 2, w, (h - nh) // 2 + nh))
    quantize(img.resize((tw, th), Image.BOX), args.colors).save(args.output)


def cmd_sprite(args):
    keyed = key_magenta(Image.open(args.input))
    crop = keyed.crop(bbox(np.array(keyed.split()[3]) > 0))
    k = args.height / crop.height
    out = crop.resize((max(1, round(crop.width * k)), args.height), Image.BOX)
    quantize(out, args.colors).save(args.output)
    print(f"{out.width}x{out.height}")


def cmd_sheet(args):
    rows, cols = map(int, args.grid.split("x"))
    keyed = key_magenta(Image.open(args.input))
    frames = scaled_frames(keyed, find_frames(keyed, rows, cols), args.height)
    if args.cell:
        cw, ch = map(int, args.cell.split("x"))
    else:
        cw = max(round(max(f.width - hx, hx) * 2) for f, hx in frames) + 2
        ch = args.height + 2
    sheet = Image.new("RGBA", (cw * cols, ch * rows), (0, 0, 0, 0))
    for i, (f, hx) in enumerate(frames):
        r, c = divmod(i, cols)
        ox = c * cw + round(cw / 2 - hx)
        oy = r * ch + ch - 1 - f.height
        sheet.paste(f, (ox, oy), f)
    quantize(sheet, args.colors).save(args.output)
    print(f"cell {cw}x{ch}")


def cmd_split(args):
    rows, cols = map(int, args.grid.split("x"))
    outs = args.output.split(",")
    keyed = key_magenta(Image.open(args.input))
    frames = scaled_frames(keyed, find_frames(keyed, rows, cols), args.height)
    for path, (f, _) in zip(outs, frames):
        q = quantize(f, args.colors)
        q.crop(bbox(np.array(q.split()[3]) > 0)).save(path)
        print(f"{path} {q.width}x{q.height}")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    for name in ("bg", "sprite", "sheet", "split"):
        s = sub.add_parser(name)
        s.add_argument("input")
        s.add_argument("output")
        s.add_argument("--colors", type=int, default=64 if name == "bg" else 32)
        if name == "bg":
            s.add_argument("--size", default="512x384")
        else:
            s.add_argument("--height", type=int, required=True)
        if name in ("sheet", "split"):
            s.add_argument("--grid", required=True)
        if name == "sheet":
            s.add_argument("--cell")
    args = p.parse_args()
    {"bg": cmd_bg, "sprite": cmd_sprite, "sheet": cmd_sheet, "split": cmd_split}[args.cmd](args)


if __name__ == "__main__":
    main()
