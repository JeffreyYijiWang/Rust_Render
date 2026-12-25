"""Analysis of native Rust RGB32F files. Run at repository root."""
import json
import subprocess
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter

out = Path(__file__).resolve().parent
exe = Path(sys.argv[2]) if len(sys.argv)>2 else Path("target/release/examples/transport.exe")
def read(name,w):
    a=np.fromfile(out/(name+".f32"),"<f4").reshape(-1,w,3)
    assert np.isfinite(a).all() and a.min() >= 0
    return a

def display(a):
    x=np.clip(gaussian_filter(a,(.5,.5,0)),0,1)
    return Image.fromarray(np.rint(255*np.where(x<.0031308,12.92*x,1.055*x**(1/2.4)-.055)).astype("uint8"))

def plate(name, panels, caption):
    w,h=panels[0][1].size
    card=Image.new("RGB",(16+(w+16)*len(panels),h+94),"#111720")
    draw=ImageDraw.Draw(card)
    def font(n):
        try: return ImageFont.truetype("segoeui.ttf",n)
        except OSError: return ImageFont.load_default()
    for i,(label,img) in enumerate(panels):
        left=16+i*(w+16)
        draw.text((left,11),label,font=font(19),fill="#f1f5fa")
        card.paste(img.resize((w,h),Image.Resampling.LANCZOS),(left,46))
    draw.text((16,h+57),caption,font=font(15),fill="#a8bbcf")
    card.save(out/(name+".png"))

def run(label,width,spp,seed,mode="sms_only",strategy="uniform",n=0):
    info=json.loads(subprocess.check_output([str(exe),"scenes/ring/ring.json",str(width),str(spp),str(seed),"12",str(out/(label+".f32")),mode,strategy,str(n)]))
    info.update(name=label,mode=mode,strategy=strategy,trials=n)
    print(label,info["seconds"],flush=True)
    return info

def experiment():
    runs=[]
    for label,mode in [("pt","filtered_pt"),("sms","sms_only")]:
        runs.append(run(label,320,48,42,mode))
    x,y=[read(k,320) for k in ("pt","sms")]
    plate("transport",[("Filtered PT",display(x)),("Bernoulli SMS",display(y)),("Absolute difference",display(abs(x-y)))],"One reflection  /  320 x 240  /  48 spp  /  linear differences before sRGB conversion")
    runs.append(run("reference",80,512,900))
    ref=read("reference",80)
    methods={"pt":("filtered_pt","uniform",0),"uniform":("sms_only","uniform",0),"guided":("sms_only","guided_mixture",0)}
    methods.update({f"unique{n}":("sms_only","uniform",n) for n in (1,4,16)})
    metrics={}
    for group in ("equal_spp","time_target"):
        for method,config in methods.items():
            k=group+"_"+method
            spp=8 if group=="equal_spp" else max(1,round(8*metrics["equal_spp_uniform"]["seconds"]/metrics["equal_spp_"+method]["seconds"]))
            errors=[]; means=[]; times=[]; trials=hits=tail=repeat=0
            for seed in range(71,75):
                name=k+str(seed)
                info=run(name,80,spp,seed,*config)
                runs.append(info)
                data=read(name,80)
                times.append(info["seconds"])
                errors.append(np.mean((data-ref)**2)**.5)
                means.append(data.mean())
                s=info["stats"]["sms"]
                hits+=s["success"];trials+=s["trials"];tail=max(tail,s["max_repeats"]);repeat+=s["repeats"]
            metrics[k]=dict(spp=spp,seconds=float(np.mean(times)),rmse=float(np.mean(errors)),rmse_se=float(np.std(errors,ddof=1)/2),mean=float(np.mean(means)),mean_se=float(np.std(means,ddof=1)/2),success=hits/max(trials,1),max_repeats=tail,repeats=repeat)
            (out/"metrics.json").write_text(json.dumps(metrics,indent=2))
            (out/"runs.json").write_text(json.dumps(runs,indent=2))

def timed():
    """Measure completed batches, excluding process startup and file I/O."""
    ref=read("reference",80).astype(float)
    results={}
    for label,mode,strategy,trials,spp in [
        ("pt","filtered_pt","uniform",0,64),
        ("uniform","sms_only","uniform",0,4),
        ("guided","sms_only","guided_mixture",0,4),
        ("unique1","sms_only","uniform",1,4),
        ("unique4","sms_only","uniform",4,2),
        ("unique16","sms_only","uniform",16,1)]:
        rows=[]
        for repeat in range(4):
            total=np.zeros_like(ref)
            elapsed=0.
            batches=[]
            while elapsed<0.40:
                seed=2000+1000*repeat+len(batches)
                info=run("timing_batch",80,spp,seed,mode,strategy,trials)
                elapsed+=info["seconds"]
                total+=read("timing_batch",80)
                average=total/(len(batches)+1)
                rmse=float(np.mean((average-ref)**2)**.5)
                batches.append(dict(seed=seed,seconds=elapsed,rmse=rmse))
            np.asarray(average,dtype="<f4").tofile(out/f"timed_{label}_{repeat}.f32")
            rows.append(dict(seconds=elapsed,spp=len(batches)*spp,rmse=rmse,
                             first_below_002=next((b["seconds"] for b in batches if b["rmse"]<.02),None),batches=batches))
        results[label]=rows
        (out/"timed.json").write_text(json.dumps(results,indent=2))

if __name__=="__main__":
    if "timed" in sys.argv: timed()
    if "experiment" in sys.argv: experiment()
    if (out/"ring.f32").exists():
        img=display(read("ring",720))
        img.save(out/"ring.png")
        paper=Path("target/panel496.png")
        if not paper.exists() and Path("target/sms-ref.pdf").exists():
            import fitz
            with fitz.open("target/sms-ref.pdf") as pdf:
                panel=fitz.Pixmap(pdf,496)
                assert (panel.width,panel.height)==(500,375)
                panel.save(str(paper))
        if paper.exists():
            plate("comparison",[("Paper   /   Figure 4a",Image.open(paper)),("Rust   /   720 x 540 at 200 spp",img)],"Zeltner, Georgiev & Jakob (2020)   /   Paper at native size, Rust reduced to 500 x 375 for comparison")
    if (out/"solved.f32").exists():
        plate("paths",[(label,display(read(name,500))) for label,name in [("XML markers","markers"),("Rust solutions","solved")]],"Illustration only   /   500 x 375   /   matching colors indicate corresponding paths")
    if (out/"normalmapped.png").exists():
        for key in ("simple","normalmapped"):
            meta=json.loads((out/(key+".json")).read_text())
            n=meta["size"]
            err=np.fromfile(out/(key+"_residual.f32"),"<f4").reshape(n,n)
            log=np.clip(-np.log10(np.maximum(err,1e-10))/10,0,1)
            Image.fromarray(np.uint8(255*np.nan_to_num(log))).save(out/(key+"_residual.png"))
        plate("basins",[(label,Image.open(out/(name+".png")).resize((450,450),Image.Resampling.NEAREST)) for label,name in [("Smooth   /   150 x 150","simple"),("Normal map   /   800 x 800","normalmapped")]],"Different notebook receivers   /   dark pixels indicate failed walks   /   gray indicates occlusion")
    if (out/"visible.png").exists():
        plate("counts",[(label,Image.open(out/(name+".png")).resize((500,374),Image.Resampling.NEAREST)) for label,name in [("Converged roots","count"),("Visible roots","visible")]],"50 starts per receiver   /   gray skipped    red 0    blue 1    green 2    pink 3")
