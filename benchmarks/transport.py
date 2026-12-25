"""Linear comparisons and low-resolution smoke gallery. Run from the repo root."""
from pathlib import Path
from subprocess import run
import json, sys, os
import numpy as np
from PIL import Image, ImageDraw

root=Path("benchmarks/transport")
root.mkdir(exist_ok=True)
exe=Path(sys.argv[1] if len(sys.argv)>1 else "target/engine/release/examples/transport.exe")
def render(scene,width,spp,seed,*args,threads=2):
    out=Path(f"target/transport-{os.getpid()}.raw")
    cmd=[str(exe),str(scene),str(width),str(spp),str(seed),str(threads),str(out),*map(str,args)]
    p=run(cmd,text=True,capture_output=True)
    if p.returncode:raise RuntimeError((p.stderr,cmd))
    rec=json.loads(p.stdout.strip().splitlines()[-1])
    im=np.fromfile(out,"<f4").reshape(rec["height"],width,3).astype(float)
    assert np.isfinite(im).all()
    out.unlink()
    rec.update(name=Path(scene).stem,params=args,mean=im.mean(),roi=im[im.shape[0]//4:3*im.shape[0]//4,width//4:3*width//4].mean())
    return rec,im

def png(im):
    return Image.fromarray(np.rint(255*np.sqrt(np.clip(im,0,1))).astype(np.uint8))

def gallery():
    items=[]
    with (root/"smoke.jsonl").open("w") as log:
        for folder in ("optics","sms"):
            for p in sorted(Path("scenes",folder).glob("*.json")):
                rec,im=render(p,96,8,42)
                print(p,rec["mean"],flush=True)
                print(json.dumps(rec),file=log,flush=True)
                # Keep the measured buffers linear and set display exposure per experiment.
                gain={"environment":.35,"studio":.35,"sphere":30,"mirror":4,"wave":4,"glass":4,
                      "interface":3,"slab":3,"rough":4,"focus":.4,"three_ray":.4,"stochastic":.4}.get(p.stem,1)
                items.append((p.stem+f"  x{gain}",png(im*gain)))
    canvas=Image.new("RGB",(4*202,((len(items)+3)//4)*158),(18,22,30))
    draw=ImageDraw.Draw(canvas)
    for i,(name,im) in enumerate(items):
        x,y=i%4*202+5,i//4*158+6
        canvas.paste(im.resize((192,128)),(x,y))
        draw.text((x+3,y+132),name.replace("_"," "),fill=(230,233,239))
    canvas.save(root/"gallery.png")

def compare():
    log=(root/("extra.jsonl" if "extra" in sys.argv else "runs.jsonl")).open("w")
    def experiment(label,p,args,ref,n=8,workers=2,budget=None):
        draws=[]
        for seed in [101,202,303,404]:
            rec,im=render(p,24,n,seed,*args,threads=workers)
            draws.append(im)
            rec.update(case=label,rmse=float(np.mean((im-ref)**2)**.5),roi_rmse=float(np.mean((im[4:12,6:18]-ref[4:12,6:18])**2)**.5),budget=budget)
            print(json.dumps(rec),file=log,flush=True)
        variance=np.var(draws,axis=0,ddof=1).mean()
        print(label,np.mean(draws),variance,flush=True)
    for scene in ["mirror","sphere","environment","studio","three_ray","rough","wave"]:
        if "base" in sys.argv and scene in ("rough","wave"):continue
        if "extra" in sys.argv and scene not in ("rough","wave"):continue
        path=Path("scenes",("sms" if scene in ("sphere","mirror","rough","wave") else "optics"),scene+".json")
        if scene in ("rough","wave"):
            _,ref=render(path,24,4096,71,"filtered_pt")
            for seed in (["uniform","two_stage"] if scene=="wave" else ["guided_mixture"]):
                experiment(scene+"-"+seed,path,["sms_only",seed],ref,16)
            experiment(scene+"-filtered",path,["filtered_pt"],ref,16)
            continue
        if scene=="three_ray":
            _,ref=render(path,24,256,71)
            for c in ["three_ray","stochastic"]:experiment(c,path.with_name(c+".json"),[],ref,32)
            continue
        if scene=="studio":
            _,ref=render(path,24,128,71)
            for n in [2,16]:
                experiment("studio"+str(n),path,[],ref,n)
                _,im=render(path,144,n,42)
                png(im).save(root/f"studio-{n}.png")
            continue
        if scene=="environment":
            cases=[]
            for mode,sampling in [("bsdf","importance"),("nee","importance"),("mis","importance"),("mis","uniform")]:
                doc=json.loads(path.read_text())
                doc["environment"].update(sampling=sampling,path=str((path.parent/doc["environment"]["path"]).resolve()))
                doc["renderer"]["integrator"]=mode
                temp=Path("target",mode+sampling+".json")
                temp.write_text(json.dumps(doc))
                cases.append((mode+sampling,temp,[]))
            _,ref=render(path,24,512,71)
        else:
            cases=[(m,path,a) for m,a in [
                ("filtered",["filtered_pt"]),("single",["sms_only","uniform",1]),
                ("unique4",["sms_only","uniform",4]),("unique16",["sms_only","uniform",16]),
                ("unique64",["sms_only","uniform",64]),("uniform",["sms_only","uniform"]),
                ("guided",["sms_only","guided_mixture"])]]
            _,ref=render(path,24,4096,71,"filtered_pt")
        for label,p,args in cases:
            experiment(scene+"-"+label,p,args,ref)
            if label in ["unique4","unique64"]:continue
            rec,_=render(p,24,4,13,*args)
            budget=.06
            n=max(1,min(4096,round(budget*4/max(.00001,rec["seconds"]))))
            experiment(scene+"-"+label+"-time",p,args,ref,n,budget=budget)
            if label=="guided":experiment(scene+"-one-worker",p,args,ref,8,1)
    log.close()
if __name__=="__main__":
    if "compare" not in sys.argv:gallery()
    if "smoke" not in sys.argv:compare()
