"""Produce a static, linear-scale comparison from recorded seed batches."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import csv
root=Path(__file__).parent
data={r["case"]:r for r in csv.DictReader((root/"summary.csv").open())}
im=Image.new("RGB",(1024,484),"#101927")
d=ImageDraw.Draw(im)
def font(n):
    for f in ["segoeui.ttf","DejaVuSans.ttf"]:
        try:return ImageFont.truetype(f,n)
        except OSError:pass
    return ImageFont.load_default(size=n)
def label(x,y,text,size=17,color="#e4edf5"):
    d.text((x,y),text,font=font(size),fill=color,anchor="lm")
label(32,40,"Sphere caustic   /   Mean linear RGB",28)
label(32,81,"24 x 16 pixels, 8 samples per pixel, 4 seeds. Whiskers show one standard error of the frame mean.",17,"#a3b7cc")
for k in range(5):
    x=265+155*k
    d.line((x,126,x,440),"#25364b",1)
    label(x-15,110,f"{k*.001:.3f}",14,"#a3b7cc")
for j,(key,title) in enumerate([("filtered","Filtered PT"),("single","1 trial"),("unique4","4 unique-root trials"),("unique16","16 unique-root trials"),("unique64","64 unique-root trials"),("uniform","Reciprocal, uniform"),("guided","Reciprocal, mixture")]):
    r=data["sphere-"+key]
    m=float(r["mean"])
    e=float(r["se_mean"])*155000
    y=149+45*j
    x=265+m*155000
    label(32,y,title)
    d.rounded_rectangle((265,y-11,x,y+11),radius=4,fill=["#9da9bf","#dfa75b","#dfa75b","#dfa75b","#dfa75b","#49cec2","#49cec2"][j])
    for a in [x-e,x+e]:d.line((a,y-7,a,y+7),"white",2)
    d.line((x-e,y,x+e,y),"white",2)
    label(909,y,f"{m:.6f}")
im.save(root/"sphere.png")
