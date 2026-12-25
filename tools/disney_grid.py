"""Generate a runnable scene and label the path-traced material chart."""
import argparse
import json
import os
from pathlib import Path
import subprocess
from PIL import Image, ImageDraw, ImageFont

ROWS = [
    ("subsurface",   "subsurface",   [.89,.95,.98], dict(specular=.05,roughness=.58)),
    ("metallic",     "metallic",     [1,.56,.04],   dict(roughness=.14)),
    ("specular",     "specular",     [.85,.006,.01],dict(roughness=.18)),
    ("specularTint", "specular_tint",[.85,.006,.01],dict(roughness=.18,specular=1)),
    ("roughness",    "roughness",    [.068,.065,.31],dict(specular=.85)),
    ("anisotropic",  "anisotropic",  [.66,.01,.22], dict(metallic=1,roughness=.31,tangent_rotation=36)),
    ("sheen",        "sheen",        [.225,.027,.006],dict(specular=0,roughness=.82,sheen_tint=0)),
    ("sheenTint",    "sheen_tint",   [.225,.027,.006],dict(specular=0,roughness=.82,sheen=1)),
    ("clearcoat",    "clearcoat",    [.008,.083,.115],dict(specular=0,roughness=.62,clearcoat_gloss=.88)),
    ("clearcoatGloss","clearcoat_gloss",[.008,.083,.115],dict(specular=0,roughness=.62,clearcoat=1)),
]
def suffix(size):
    return "" if size==800 else f"_{size}"

def scene(size):
    materials={}
    objects=[]
    for j,(_,key,color,fixed) in enumerate(ROWS):
        for i in range(11):
            name=f"{key}_{i:02d}"
            materials[name]=dict(type="disney",base_color=color,**fixed,**{key:i/10})
            objects.append(dict(type="sphere",center=[round((i-5)*2.25,3),round((4.5-j)*2.25,3),0],
                                radius=1,material=name))
    doc=dict(camera=dict(image_width=size,image_height=size,aspect_ratio=1,samples_per_pixel=64,
                         max_depth=2,lookfrom=[0,0,400],lookat=[0,0,0],vfov=3.59,focus_dist=400),
             renderer=dict(integrator="mis",acceleration="sah",seed=42),
             environment=dict(type="latlong",path="../optics/maps/disney_studio.exr",
                              camera_visible=False,sampling="importance",intensity=1),
             materials=materials,objects=objects)
    Path(f"scenes/brdf/disney_grid{suffix(size)}.json").write_text(json.dumps(doc,indent=2)+"\n")

def font(choices,size):
    for name in choices:
        try:return ImageFont.truetype(name,size)
        except OSError:pass
    raise RuntimeError("Install Times New Roman or DejaVu Serif to draw the labels.")

def label(size,source=None,output=None):
    output=output or Path(f"benchmarks/images/brdf/disney_grid{suffix(size)}.png")
    im=Image.open(source or f"target/disney-swatches{suffix(size)}.png").convert("RGB")
    assert im.size==(size,size)
    scale=size//800
    draw=ImageDraw.Draw(im)
    roman=font(["times.ttf","DejaVuSerif.ttf"],21*scale)
    italic=font(["timesi.ttf","DejaVuSerif-Italic.ttf"],20*scale)
    for i in range(11):
        draw.text(((175+58*i)*scale,30*scale),f"{i/10:.1f}",font=roman,fill="#101010",anchor="mm")
    for j,(title,*_) in enumerate(ROWS):
        draw.text((77*scale,(85+74*j)*scale),title,font=italic,fill="#101010",anchor="mm")
    output.parent.mkdir(exist_ok=True,parents=True)
    im.save(output)
    print(output)

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--samples",type=int,default=1024)
    parser.add_argument("--size",type=int,choices=(800,1600),default=800)
    parser.add_argument("--threads",type=int)
    parser.add_argument("--exe",type=Path,help="Use an already built disney_grid example")
    opts=parser.parse_args()
    scene(opts.size)
    cmd=[str(opts.exe)] if opts.exe else ["cargo","run","--release","--example","disney_grid","--"]
    workers=opts.threads if opts.threads is not None else (getattr(os,"process_cpu_count",os.cpu_count)() or 1)
    subprocess.run([*cmd,str(opts.samples),str(workers),str(opts.size)],check=True)
    label(opts.size)
