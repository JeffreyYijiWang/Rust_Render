"""Compare Rust EXRs with the original renders in a portable gallery."""
import argparse
import json
import shutil
import zipfile
from pathlib import Path
from PIL import Image
from study_gallery import process

root = Path("benchmarks/rooms")
site = root / "site"
titles = {
    "ajax": ("Ajax", "A warm key shapes the face, with cool fill under the helmet and a rim along the shoulder."),
    "dragon": ("Dragon", "The same three lights trace the horns and scales above a matte floor."),
    "water-caustic": ("Water caustic", "Light refracts through the waves and gathers into bright bands on the walls and floor."),
    "veach-bidir": ("Veach’s room", "An upward lamp lights the ceiling while a narrow beam passes through glass onto the table."),
}

def publish(archives, ajax):
    html = """<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Portraits and interiors · Rust renderer</title>
<style>
body{background:#151719;color:#f3eee6;font:16px/1.5 system-ui;margin:auto;max-width:1250px;padding:4vw}
header,footer{border-top:1px solid #555;padding:22px 0}
h1,h2{font:normal clamp(36px,6vw,76px)/1.12 Georgia,serif;margin:12px 0}
h2{font-size:32px}small,a{color:#e5bb89}p,footer{color:#cbcaca}p{max-width:65ch;margin:8px 0}
main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,420px),1fr));gap:42px 3vw;margin:14px 0 50px}
a{text-underline-offset:4px}
.compare{--split:50%;position:relative;overflow:hidden;margin-bottom:12px;background:#292929}
.compare img{width:100%;height:auto;display:block}
.compare .original{position:absolute;inset:0;clip-path:inset(0 calc(100% - var(--split)) 0 0)}
.compare input{position:absolute;inset:0;width:100%;height:100%;margin:0;opacity:0;cursor:ew-resize;touch-action:pan-y}
.compare:focus-within{outline:3px solid #e5bb89;outline-offset:4px}
.divide{position:absolute;top:0;bottom:0;left:var(--split);transform:translateX(-50%);width:2px;background:white;box-shadow:0 0 5px #0009;pointer-events:none}
.divide:after{content:"↔";position:absolute;top:50%;left:50%;transform:translate(-50%,-50%);background:#151719de;border:2px solid white;border-radius:50%;width:38px;text-align:center;font:24px/38px system-ui}
.labels{display:flex;justify-content:space-between;font-size:14px;margin-bottom:8px;color:#efe1cc}
.labels span:last-child{text-align:right}
</style>
<header><small>RUST RENDERER &nbsp; / &nbsp; LIGHTING STUDIES</small><h1>Portraits and interiors</h1>
<p>Drag across each image to reveal the reference on the left or the final Rust render on the right. Use the arrow keys for fine adjustments.</p></header><main>"""
    for i, (name, (title, desc)) in enumerate(titles.items(), 1):
        meta = json.loads((root / f"{name}.json").read_text())
        process(name, root, site, meta["exposure"], save_raw=name=="dragon",
                filmic=meta["method"]=="photon")
        ref = site / f"{name}-reference.png"
        if name == "dragon":
            label = "Rust · before denoising"
        elif name == "ajax":
            label = "Original · ambient occlusion"
            shutil.copyfile(ajax, ref)
        else:
            label = "Original · Tungsten"
            with zipfile.ZipFile(archives / f"{name}.zip") as source:
                ref.write_bytes(source.read(f"{name}/TungstenRender.png"))
        w, h = meta["width"], meta["height"]
        with Image.open(ref) as im:
            im.load()
            assert im.size == (w, h)
        for ext in ("webp", "png"):
            with Image.open(site / f"{name}.{ext}") as im:
                im.load()
                assert im.size == (w, h)
        paths = meta["light_paths"]
        stats = f'{w} × {h} · {meta["samples"]} spp'
        if paths:
            stats += f" · {paths:,} light paths"
            shutil.copyfile(Path("target/study-assets") / name / "LICENSE.txt", site / f"{name}.txt")
        html += f"""<article>
<div class="labels"><span>{label}</span><span>Rust · final</span></div>
<div class="compare">
<img src="{name}.png" alt="{title} — Rust final" width="{w}" height="{h}">
<img class="original" src="{ref.name}" alt="{title} — {label}" width="{w}" height="{h}">
<span class="divide"></span>
<input type="range" min="0" max="100" value="50" aria-label="{title} — percentage of {label} visible">
</div>
<small>0{i} &nbsp; / &nbsp; {stats}</small><h2>{title}</h2><p>{desc}</p>
<a href="{ref.name}">Left PNG</a> &nbsp; · &nbsp; <a href="{name}.png">Final PNG</a></article>"""
    html += """</main>
<script>
for (const slider of document.querySelectorAll('.compare input')) {
  const update = () => slider.parentElement.style.setProperty('--split', slider.value + '%');
  slider.addEventListener('input', update);
  update();
}
</script>
<footer>Final images rendered in Rust with CPU parallelism, Open Image Denoise and highlight compression.
Ajax uses the DIRT ambient occlusion reference. The dragon shows the same Rust exposure before and after denoising.
<p>Room scenes by Benedikt Bitterli, CC0 · <a href="water-caustic.txt">Water</a> · <a href="veach-bidir.txt">Veach</a></p></footer></html>"""
    (site / "index.html").write_text(html, encoding="utf-8")
    archive = shutil.make_archive(str(root / "room-gallery"), "zip", site)
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None
        assert all(z.read(p.name) == p.read_bytes() for p in site.iterdir() if p.is_file())

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--archives", type=Path, default=Path.home()/"Downloads")
    parser.add_argument("--ajax", type=Path, default=Path.home()/"OneDrive/Documents/GitHub/dirt-s26-JeffreyYijiWang/scenes/03_sampling/ajax-ao-ref.png")
    publish(**vars(parser.parse_args()))
