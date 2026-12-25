"""Render audit plates from saved observations. Run from the repository root."""
from pathlib import Path
import os, json
os.environ["OPENCV_IO_ENABLE_OPENEXR"]="1"
import cv2
import numpy as np
from PIL import Image,ImageDraw,ImageFont
root=Path(__file__).resolve().parent
out=root/"export"
def font(n):
    try: return ImageFont.truetype("segoeui.ttf",n)
    except OSError: return ImageFont.load_default()
def srgb(a):
    x=np.clip(a,0,1)
    return Image.fromarray(np.rint(255*np.where(x<=.0031308,12.92*x,1.055*x**(1/2.4)-.055)).astype("uint8"))
def plate(file,items,title,sub,cols=3):
    w,h=items[0][1].size
    result=Image.new("RGB",(24+cols*(w+18),94+((len(items)+cols-1)//cols)*(h+56)),"#121923")
    d=ImageDraw.Draw(result)
    d.text((20,12),title,font=font(24),fill="white")
    d.text((20,50),sub,font=font(15),fill="#a6b9d2")
    for i,(name,img) in enumerate(items):
        x=20+i%cols*(w+18);y=84+i//cols*(h+56)
        d.text((x,y),name,font=font(17),fill="#80dbc8")
        result.paste(img,(x,y+30))
    result.save(root/(file+".png"))
before,after=[Image.open(root/(s+".png")).convert("RGB") for s in ("before","after")]
diff=np.abs(np.asarray(after,dtype=float)-np.asarray(before))
plate("comparison",[("Previous Smith masking",before),("Disney v3",after),("Display difference × 8",Image.fromarray(np.uint8(np.clip(diff*8,0,255))))],"Disney 2012   /   Primary masking correction","Same scene, HDR lighting, exposure and seed 42   •   320 × 320   •   32 samples per pixel")
if (root/"mirror.exr").exists():
    def load(key): return cv2.imread(str(root/(key+".exr")),cv2.IMREAD_UNCHANGED)[:,:,::-1]
    def large(x): return srgb(x).resize((236,236))
    plate("lighting",[(key,large(load(name))) for key,name in zip(["Directional","Oracle","Broad source","Mirror","Mirror · yaw 90°","Matte","Matte · yaw 90°","White balance","Exposure +1"],["sun","sun-oracle","cap","mirror","mirror90","matte","matte90","matte","matte"])][:7]+[("White balance",large(load("matte")*[1.22,1,.8])),("Exposure +1",large(load("matte")*2))],"Illumination controls","One light, then a wider source. The same HDR map is rotated only in the yaw test.")
    x=load("mirror")
    a=large(x)
    import io
    stream=io.BytesIO()
    a.save(stream,"JPEG",quality=30)
    plate("display",[("Unit exposure",a),("Exposure −2",large(.25*x)),("Reinhard",large(x/(x+1))),("Linear bytes",Image.fromarray(np.uint8(255*x.clip(0,1))).resize(a.size)),("Downsample to 48",a.resize((48,48)).resize(a.size)),("JPEG quality 30",Image.open(stream))],"Display controls","One unchanged linear mirror frame. Only the display processing varies.")
    hdr=cv2.imread("scenes/optics/maps/disney_studio.exr",cv2.IMREAD_UNCHANGED)
    print("HDR",hdr.shape,hdr.min(),hdr.max(),"direct error",abs(load("sun")-load("sun-oracle")).max())
if not (out/"manifest.json").exists(): quit()
m=json.loads((out/"manifest.json").read_text())
grid=[c for c in m["cases"] if c["id"].startswith("fig16/")]
assert len(grid)==110
def img(c,key):
    return Image.open(out/c["folder"]/(key+".png")).convert("RGB")
for key in ["sphere","total","diffuse","primary","sheen","coat"]:
    canvas=Image.new("RGB",(1086,903),"#121923")
    d=ImageDraw.Draw(canvas)
    d.text((16,10),"Figure 16   /   "+key,font=font(21),fill="white")
    for i,c in enumerate(grid):
        j=i%11
        x=154+j*84;y=63+i//11*83
        if i<11:d.text((x+26,35),f"{j/10:.1f}",font=font(16),fill="#93dbca")
        if j==0:d.text((12,y+26),c["id"].split("/")[1],font=font(16),fill="white")
        canvas.paste(img(c,key).resize((79,79)),(x,y))
    canvas.save(root/(key+".png"))
items=[(str(c["parameters"]["roughness"]),img(c,key)) for key in ["diffuse","total"] for c in m["cases"] if c["id"].startswith("fig17/")]
plate("roughness",items,"Figure 17   /   Red dielectric","Diffuse above, complete below   •   θh right, θd up, φd 90°   •   sRGB at unit exposure",6)
im=img(grid[24],"total").resize((520,520))
d=ImageDraw.Draw(im)
for label,pos,point in [("Fresnel",(260,60),(245,9)),("Specular ridge",(80,160),(4,168)),("Diffuse",(230,255),(206,268)),("Grazing retroreflection",(218,422),(496,507))]:
    d.line([pos,point],fill="#72e2d2",width=2)
    d.text(pos,label,font=font(19),stroke_width=2,stroke_fill="black",fill="white")
im.save(root/"annotated.png")
if (out/"metrics.json").exists():
    report=json.loads((out/"metrics.json").read_text())
    print("metric rows",len(report),"nonfinite",sum(z["nonfinite"] for z in report))
    for key in m["lobes"]:
        a=[z for z in report if z["lobe"]==key]
        print(key,"valid",sum(z["valid"] for z in a),"max",np.max([z["max"] for z in a],axis=0),"relative",np.max([z["max_relative"] for z in a]))
import matplotlib.pyplot as plt
h=np.geomspace(1e-5,1.56,512)
fig,axes=plt.subplots(1,2,figsize=(10,4))
for ax in axes:
    ax.set_yscale("log")
    ax.set_xlabel("Half angle (degrees)")
    ax.set_ylabel("D")
    ax.grid(alpha=.2)
a=.006
axes[0].plot(np.degrees(h),a*a/(np.pi*(np.sin(h)**2+a*a*np.cos(h)**2)**2),label="GGX")
axes[0].plot(np.degrees(h),np.exp(-(np.tan(h)/.013)**2)/(np.pi*.013**2*np.cos(h)**4),label="Beckmann")
axes[0].plot(np.degrees(h),12002*np.cos(h)**12000/(2*np.pi),label="Blinn")
axes[0].set(xlim=(0,4),ylim=(1e-4,1e5),title="Figure 9 · analytic controls")
b=.1**2
for g in [1,1.5,2]:
    k=(b-1)/np.log(b) if g==1 else (1-g)*(b-1)/(b**(1-g)-1)
    axes[1].plot(np.degrees(h),k/(np.pi*(1+(b-1)*np.cos(h)**2)**g),label=f"γ = {g}")
axes[1].set_title("Figure 18 · GTR, α = 0.1")
for ax in axes: ax.legend()
fig.tight_layout()
fig.savefig(root/"distributions.png")
# Optional user-provided paper chart and the earlier renderer atlas.
import sys
if len(sys.argv)>1:
    original=Image.open(sys.argv[1]).convert("RGB")
    earlier=Image.open("benchmarks/images/brdf/disney_grid_1600.png").convert("RGB")
    mask=Image.new("L",(64,64))
    ImageDraw.Draw(mask).ellipse((1,1,62,62),fill=255)
    def swatch(im,x,y,r):
        patch=im.crop((x-r,y-r,x+r,y+r)).resize((64,64),Image.Resampling.LANCZOS)
        return Image.composite(patch,Image.new("RGB",patch.size,"#121923"),mask)
    card=Image.new("RGB",(914,1468),"#121923")
    draw=ImageDraw.Draw(card)
    draw.text((18,10),"Figure 16   /   Aligned silhouettes",font=font(24),fill="white")
    draw.text((18,48),"Top of each pair · supplied reference      Bottom · previous Rust HDR atlas      Qualitative comparison",font=font(15),fill="#8ad7cf")
    for i,c in enumerate(grid):
        j=i%11
        row=i//11
        left=153+68*j
        top=84+138*row
        if j==0: draw.text((12,top+52),c["id"].split("/")[1],font=font(16),fill="white")
        card.paste(swatch(original,404+110*j,155+110*row,47),(left,top))
        card.paste(swatch(earlier,350+116*j,170+148*row,55),(left,top+65))
    card.save(root/"aligned.png")
