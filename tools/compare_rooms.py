"""Measure room lighting in linear EXRs before denoising or tone mapping."""
import argparse
import json
import os
from pathlib import Path
from zipfile import ZipFile

os.environ["OPENCV_IO_ENABLE_OPENEXR"] = "1"
import cv2
import numpy as np

# Fixed 1024-square crops. Compare boundary strips separately from wall interiors.
regions = {
    "water-caustic": {
        "above_water": (310, 150, 720, 195),
        "under_water": (310, 410, 720, 800),
        "tall_box_shaded_side": (192, 685, 228, 935),
        "short_box_shaded_side": (817, 864, 852, 970),
        "underwater_floor": (400, 947, 615, 1015),
        "tall_box_top": (174, 655, 367, 662),
        "short_box_top": (671, 844, 850, 852),
        "ceiling_seam": (400, 124, 710, 132),
    },
    "veach-bidir": {
        "back_wall": (320, 340, 680, 530),
        "ceiling_seam": (470, 181, 790, 193),
        "left_wall_seam": (175, 407, 189, 695),
    },
}


def luminance(bgr):
    return bgr.astype(np.float64) @ np.array([.0722, .7152, .2126])


def measure(name, archives, folder):
    with ZipFile(archives / f"{name}.zip") as archive:
        data = archive.read(f"{name}/TungstenRender.exr")
        reference = cv2.imdecode(np.frombuffer(data, np.uint8), -1)
    rendered = cv2.imread(str(folder / f"{name}.exr"), -1)
    assert rendered.shape == reference.shape == (1024, 1024, 3)
    assert np.isfinite(rendered).all()
    stats = {}
    for label, (x0, y0, x1, y1) in regions[name].items():
        ref, rust = [luminance(im[y0:y1, x0:x1]) for im in (reference, rendered)]
        assert np.isfinite(ref).all()
        stats[label] = dict(reference=ref.mean(), rust=rust.mean(),
                            ratio=rust.mean()/ref.mean())
    return stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--archives", type=Path, default=Path.home() / "Downloads")
    parser.add_argument("--folder", type=Path, default=Path("benchmarks/rooms"))
    args = parser.parse_args()
    print(json.dumps({name: measure(name, args.archives, args.folder)
                      for name in regions}, indent=2))
