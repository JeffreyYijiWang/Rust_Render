"""Publish and validate the 1600 px Figure 13 camera + caustic passes."""
import json
import os
from pathlib import Path
import shutil
import sys
import zipfile

os.environ["OPENCV_IO_ENABLE_OPENEXR"] = "1"
import cv2
import numpy as np
from PIL import Image

src = Path(sys.argv[1])
volume = len(sys.argv) == 3 and sys.argv[2] == "--volume"
dst = Path("docs/showcase/shop")
if volume:
    dst = dst / "volume"
dst.mkdir(parents=True, exist_ok=True)
variant_name = "volume" if volume else "combine"
base = f"13_scene-{variant_name}-42"
passes = {}
for variant in (["camera", "volume"] if volume else ["camera", "caustics", "combine"]):
    meta = json.loads((src / f"13_scene-{variant}-42.json").read_text())
    assert (meta["width"], meta["height"], meta["spp"], meta["max_depth"]) == (1600,1600,200,50)
    passes[variant] = meta
passes["camera"]["method"] = "Direct and environment lighting with approximate glints"
assert passes["camera"]["rays_per_light"] == 0
if not volume:
    assert passes["caustics"]["solver"] == passes["combine"]["solver"]
for multi in (False, True):
    assert sum(s["unique_roots"] for s in passes[variant_name]["solver"] if s["multi"] == multi)>0
manifest = dst / "settings.json"
layers = ["ordinary", "glints", "single", "multi", "beauty"]
total = np.zeros((1600,1600,3), dtype=np.float64)
if volume:
    layers.insert(-1, "scatter")
package = src / ("shop-volume-1600.zip" if volume else "shop-1600.zip")
with zipfile.ZipFile(package, "w", zipfile.ZIP_STORED) as archive:
    for layer in layers:
        stem = base if layer == "beauty" else f"{base}-{layer}"
        data = cv2.imread(str(src / f"{stem}.exr"),cv2.IMREAD_UNCHANGED)
        assert data.shape == total.shape and np.isfinite(data).all() and data.max()>0
        if layer != "beauty":
            total += data
        else:
            np.testing.assert_allclose(total, data, rtol=2e-7, atol=1e-7)
        with Image.open(src / f"{stem}.png") as im:
            assert im.size == (1600,1600)
            im.load()
            im.thumbnail((720,720) if layer == "beauty" else (380,380),Image.Resampling.LANCZOS)
            im.save(dst / f"{layer}.jpg",quality=91)
        shutil.copyfile(src / f"{stem}.png",dst / f"{layer}.png")
        print(layer, data.mean(axis=(0,1),dtype=np.float64)[::-1],data.max())
        for ext in ("exr","png"):
            archive.write(src / f"{stem}.{ext}",f"{layer}.{ext}")
    manifest.write_text(json.dumps(passes,indent=2)+"\n", encoding="utf8")
    archive.write(manifest,manifest.name)
with zipfile.ZipFile(package) as archive:
    assert archive.testzip() is None

if volume:
    # Matching native-pixel crops derived from the visible scattering footprint.
    clear = dst.parent / "beauty.png"
    if clear.exists():
        with Image.open(dst / "scatter.png") as scatter:
            x0, y0, x1, y1 = scatter.getbbox()
        box = (max(0,x0-64),max(0,y0-64),min(1600,x1+64),min(1600,y1+64))
        width, height = box[2]-box[0], box[3]-box[1]
        pair = Image.new("RGB",(2*width+4,height),"#17202b")
        for i,name in enumerate((clear,dst/"beauty.png")):
            with Image.open(name) as im:
                pair.paste(im.crop(box), (i*(width+4),0))
        pair.save(dst.parent / "pedestal.png")
