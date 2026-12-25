"""Wall-clock experiment. Only launch new batches until the budget expires."""
import json,sys,time,os
from pathlib import Path
import numpy as np
import psutil
root=Path(__file__).parent
exe=sys.argv[1] if len(sys.argv)>1 else 'target/engine/release/examples/transport.exe'
raw=Path("target",f"budget-{os.getpid()}.raw")
def draw(scene,seed,n,args):
    proc=psutil.Popen([exe,str(scene),'24',str(n),str(seed),'2',str(raw),*args],stdout=-1,stderr=-1,text=True)
    peak=0
    while proc.poll() is None:
        try:
            info=proc.memory_info()
            peak=max(peak,getattr(info,"peak_wset",info.rss))
        except psutil.Error:pass
        time.sleep(.005)
    out,err=proc.communicate()
    if proc.returncode:raise RuntimeError(err)
    im=np.fromfile(raw,"<f4").reshape(16,24,3).astype(float)
    raw.unlink()
    return im,json.loads(out.strip().splitlines()[-1]),peak
def run(name,scene,reference,args,seed,f):
    total=0
    samples=0
    peak=0
    setup=render=0
    budget=1.5
    start=time.perf_counter()
    while not samples or time.perf_counter()-start<budget:
        n=4
        x,r,p=draw(scene,seed+samples,n,args)
        peak=max(peak,p)
        total+=x*n
        samples+=n
        setup+=r["prep"]
        render+=r["seconds"]
    wall=time.perf_counter()-start
    y=total/samples
    error=(reference-y)**2
    roi=np.s_[4:12,6:18]
    print(json.dumps(dict(name=name,seed=seed,spp=samples,setup=setup,render=render,wall=wall,budget=budget,peak_bytes=peak,
        mean=y.mean(),rmse=error.mean()**.5,roi_mean=y[roi].mean(),roi_rmse=error[roi].mean()**.5)),file=f,flush=True)
with (root/"timed.jsonl").open("w") as f:
    for case in ["sphere","mirror","environment"]:
        if case=="environment":
            scene=Path("scenes/optics/environment.json")
            reference=draw(scene,71,512,[])[0]
            cfg=json.loads(scene.read_text())
            cfg["environment"]["path"]=str((scene.parent/cfg["environment"]["path"]).resolve())
            for mode,sampling in [("bsdf","importance"),("nee","importance"),("mis","importance"),("mis","uniform")]:
                cfg["renderer"]["integrator"]=mode
                cfg["environment"]["sampling"]=sampling
                p=Path("target/timed-env.json")
                p.write_text(json.dumps(cfg))
                for seed in [101,202,303,404]:run(case+"-"+mode+sampling,p,reference,[],seed,f)
        else:
            scene=Path("scenes/sms",case+".json")
            reference=draw(scene,71,4096,["filtered_pt"])[0]
            for label,options in [("filtered",["filtered_pt"]),("single",["sms_only","uniform","1"]),("unique16",["sms_only","uniform","16"]),("uniform",["sms_only","uniform"]),("guided",["sms_only","guided_mixture"])]:
                for seed in [101,202,303,404]:run(case+"-"+label,scene,reference,options,seed,f)
