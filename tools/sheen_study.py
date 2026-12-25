"""Compare the Disney swatches under identical lighting with and without a rear strip."""
import argparse
from pathlib import Path
import json
import subprocess
import tempfile
import numpy as np
from PIL import Image, ImageDraw
from disney_grid import font

ROOT = Path("benchmarks/images/brdf")
SIDE = 196
NAMES = ("sheen_00", "sheen_10", "sheen_tint_10")
LABELS = ("No sheen", "White sheen", "Tinted sheen")
RIM = dict(type="directional", direction=[0, -0.54, 0.84], radiance=[2.3]*3)


def run(exe, samples, workers):
    doc = json.loads(Path("scenes/brdf/disney_grid_1600.json").read_text())
    # A centered camera with the same distance, projection and exposure as the grid.
    doc["camera"].update(image_width=SIDE, image_height=SIDE, aspect_ratio=1,
                         lookfrom=[0,0,40], focus_dist=40,
                         vfov=float(2*np.degrees(np.arctan(1.06/40))), samples_per_pixel=samples)
    doc["environment"]["path"] = str(Path("scenes/optics/maps/disney_studio.exr").resolve())
    mats = doc["materials"]
    doc["objects"] = [dict(type="sphere", center=[0,0,0],radius=1,material="subject")]
    canvas=Image.new("RGB",(920,556),(23,26,33))
    pen=ImageDraw.Draw(canvas)
    heading=font(["segoeuib.ttf","DejaVuSans-Bold.ttf"],22)
    regular=font(["segoeui.ttf","DejaVuSans.ttf"],17)
    pen.line((24,76,896,76),fill="#444952")
    pen.line((24,310,896,310),fill="#444952")
    y,x=np.indices((SIDE,SIDE))
    dist=np.hypot(y+.5-SIDE/2,x+.5-SIDE/2)
    radius=SIDE/2/(1.06*np.sqrt(1-1/1600))
    cover=np.clip(radius+.5-dist,0,1)[:,:,None]
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        scene,raw=Path(tmp)/"study.json",Path(tmp)/"rgb.bin"
        for row,lights in enumerate(([],[RIM])):
            doc["lights"]=lights
            pen.text((24,186+row*234),("Studio","Studio + rim")[row],font=heading,anchor="lm",fill="#f3f5fa")
            pen.text((24,217+row*234),("EXR only","Light from behind")[row],font=regular,anchor="lm",fill="#b6c2d1")
            for col,name in enumerate(NAMES):
                cx=305+236*col
                if not row:
                    pen.text((cx,29),LABELS[col],font=heading,anchor="mm",fill="#f3f5fa")
                    pen.text((cx,56),("Sheen 0","Sheen 1, tint 0","Sheen 1, tint 1")[col],
                             font=regular,anchor="mm",fill="#b6c2d1")
                doc["materials"]={"subject":mats[name]}
                if col==1 and row:
                    fixture={**doc, "environment": {**doc["environment"],"path":"../optics/maps/disney_studio.exr"}}
                    Path("scenes/brdf/sheen_rim.json").write_text(json.dumps(fixture,indent=2)+"\n")
                scene.write_text(json.dumps(doc))
                subprocess.run([str(exe),str(scene),str(SIDE),str(samples),"42",str(workers),str(raw)],
                               check=True,stdout=subprocess.DEVNULL)
                a=np.fromfile(raw,"<f4").reshape(SIDE,SIDE,3)
                assert np.isfinite(a).all()
                # Top arc, immediately inside the silhouette. Exclude antialiased pixels.
                arc=(dist>radius*.93)&(dist<radius*.98)&(y<SIDE/2-.85*radius)
                print(("studio","rim")[row],name,"linear RGB",a[arc].mean(axis=0),flush=True)
                a=a/np.maximum(cover,.001)
                shoulder=np.where(a<.68,a,.68+.32*(1-np.exp(-(a-.68)/.32)))
                pixel=255*np.sqrt(np.maximum(shoulder,0))*cover+(1-cover)*[23,26,33]
                canvas.paste(Image.fromarray(np.rint(pixel).astype(np.uint8)),(cx-SIDE//2,96+234*row))
    ROOT.mkdir(parents=True,exist_ok=True)
    canvas.save(ROOT/"sheen_study.png")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe",default="target/engine/release/examples/transport.exe")
    parser.add_argument("--samples",type=int,default=512)
    parser.add_argument("--threads",type=int,default=4)
    opts=parser.parse_args()
    run(opts.exe,opts.samples,opts.threads)
