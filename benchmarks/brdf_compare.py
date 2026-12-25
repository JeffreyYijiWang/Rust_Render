"""Compare matched saved device and CPU frames using normalized display RGB."""
import csv
from pathlib import Path
import numpy as np
from PIL import Image
root = Path("benchmarks/images/brdf")
with Path("benchmarks/results/brdf-devices.csv").open("w", newline="") as f:
    w=csv.writer(f)
    w.writerow(["scene","device","mse","rmse","mae","psnr_db"])
    for scene,device in (("gallery","query"),("gallery","pipeline"),("comparison","gpu")):
        def read(name):
            return np.asarray(Image.open(root/f"{scene}-{name}.png"),dtype=np.float64)/255.
        diff=np.abs(read(device)-read("cpu"))
        mse=np.mean(diff*diff)
        w.writerow([scene,device,mse,np.sqrt(mse),diff.mean(),-10*np.log10(mse) if mse else "inf"])
        Image.fromarray(np.minimum(255,diff*1020).astype("uint8")).save(root/f"{scene}-{device}-diff.png")
