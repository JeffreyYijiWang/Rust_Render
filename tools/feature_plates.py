"""Build the feature plates from JSON via the standard Rust CLI."""
from pathlib import Path
import subprocess
import sys
from PIL import Image, ImageDraw, ImageFont

out = Path('docs/showcase')
out.mkdir(exist_ok=True)
font = ImageFont.load_default(size=20)


def plate(name, jobs):
    board = Image.new("RGB", (1200, 640), "#101925")
    draw = ImageDraw.Draw(board)
    for i, (label, scene, args) in enumerate(jobs):
        path = Path("target") / f"{name}-{i}.png"
        subprocess.run([sys.argv[1], f"scenes/{scene}.json", "--width", "400",
                        "--backend", "rayon", "--output", path, *args.split()], check=True)
        with Image.open(path) as im:
            im.thumbnail((396, 274))
            x, y = i % 3 * 400, i // 3 * 320
            board.paste(im, (x+(400-im.width)//2, y+(274-im.height)//2))
            draw.text((x+200,y+294), label, fill="#d6ede9", anchor="mm", font=font)
    board.save(out / f"{name}.png")


plate("viewer", [(label, "transport", "--samples 32 "+flags) for label,flags in [
    ("B   /   Beauty", "--integrator mis"), ("N   /   Normals", "--integrator normals"),
    ("H   /   Albedo", "--integrator albedo"), ("J   /   Depth", "--integrator depth"),
    ("Adaptive sample count", "--adaptive --min-samples 4 --debug-view samples"),
    ("Sample variation", "--debug-view variance")]])
plate("display", [(label, "transport", "--samples 32 "+flags) for label,flags in [
    ("Linear", "--tone-map linear"), ("Reinhard", "--tone-map reinhard"),
    ("ACES", "--tone-map aces"), ("Exposure -2 EV", "--exposure=-2"),
    ("Exposure +1 EV", "--exposure 1"), ("Exposure +2 EV", "--exposure 2")]])
plate("scenes", [(label, scene, "--samples 48 --depth 12") for label,scene in [
    ("Defocus", "depth_of_field"), ("Image texture", "earth"),
    ("Procedural noise", "perlin_spheres"), ("Area lights", "simple_light"),
    ("Participating media", "cornell_smoke"), ("Refraction", "cornell_glass_final")]])
