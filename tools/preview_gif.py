"""Encode the Rust preview recorder's PNGs with a shared palette and 30 s playback."""
import argparse
import csv
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("source", type=Path)
parser.add_argument("dest", type=Path)
parser.add_argument("size", nargs="?", type=int)
parser.add_argument("--title", default="LIVE PREVIEW")
args = parser.parse_args()
source, dest, size = args.source, args.dest, args.size
with (source / "frames.csv").open() as f:
    frames = list(csv.DictReader(f))
if len(frames) < 2 or frames[-1]["complete_pass"] != "true":
    raise ValueError("Wait for the render to finish")
# Keep memory and GIF size bounded for long captures.
n = min(60, len(frames))
frames = [frames[round(i*(len(frames)-1)/(n-1))] for i in range(n)]
with Image.open(source / frames[-1]["file"]) as final:
    w, h = final.size
    palette = final.convert("RGB").quantize(252)
palette.putpalette(palette.getpalette()[:756] + [13,20,30, 91,227,201, 255,255,255, 63,78,96])
font = ImageFont.load_default(size=max(12, w//47))
images = []
for row in frames:
    with Image.open(source / row["file"]) as im:
        frame = im.convert("RGB").quantize(palette=palette, dither=Image.Dither.NONE)
    draw = ImageDraw.Draw(frame)
    if w >= 800 and h >= 200:
        draw.rectangle((0,h-86,w,h), fill=252)
        draw.text((28,h-66), "RUST   /   " + args.title, font=font, fill=253)
        label = f'{float(row["elapsed_s"]):.1f} s    /    {float(row["mean_spp"]):.2f} avg spp'
        draw.text((w-28,h-66), label, font=font, anchor="ra", fill=254)
        draw.rectangle((0,h-9,w,h), fill=255)
        draw.rectangle((0,h-9,w*float(row["mean_spp"])/float(frames[-1]["mean_spp"]),h),fill=253)
    if size:
        frame = frame.convert("RGB")
        frame.thumbnail((size, size), Image.Resampling.LANCZOS)
        frame = frame.quantize(palette=palette, dither=Image.Dither.NONE)
    images.append(frame)
# GIF timestamps have centisecond resolution. Hold the final frame for 3 s.
times = [round(2700*i/(n-1)) for i in range(n)] + [3000]
images[0].save(dest, save_all=True, append_images=images[1:], optimize=True,
               duration=[10*(b-a) for a,b in zip(times,times[1:])], loop=0, disposal=1)
with Image.open(dest) as gif:
    elapsed = 0
    for i in range(gif.n_frames):
        gif.seek(i)
        elapsed += gif.info["duration"]
    assert elapsed == 30000 and gif.size == images[0].size
    print(gif.size, gif.n_frames, elapsed, dest.stat().st_size)
