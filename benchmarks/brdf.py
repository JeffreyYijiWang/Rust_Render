"""Run in repo root. Compare displayed samples and time against a finite independent reference."""
import csv,json,math,subprocess,sys
from pathlib import Path
from PIL import Image
import numpy as np
exe=Path(sys.argv[1]).resolve()
dest=Path("benchmarks/images/brdf")
dest.mkdir(parents=True,exist_ok=True)
out=Path("benchmarks/results")
out.mkdir(exist_ok=True,parents=True)
def run(model,label,flags):
    path=dest/f"{model}-{label}.png"
    cmd=[exe,f"scenes/brdf/{model}.json","--backend","rayon","--threads","2","--width","48",
         "--depth","6","--batch-size","1","--stats","--output",path,*flags]
    proc=subprocess.run(cmd,text=True,capture_output=True,check=True)
    stats=next(json.loads(x) for x in proc.stdout.splitlines() if x.startswith("{"))
    return np.asarray(Image.open(path),dtype=float)/255.,stats
with (out/"brdf-error.csv").open("w",newline="") as fp:
    w=csv.writer(fp)
    w.writerow(["model","trial","spp","seconds","primary_per_s","rays_per_s","mse","rmse","psnr_db","first_tested_under_0.1"])
    for model in ["lambertian","phong","blinn_phong","cook_torrance","disney","disney_bsdf"]:
        ref,_=run(model,"reference",["--samples","96","--seed","529"])
        reached=False
        for label,options in [(str(n),["--samples",str(n)]) for n in (1,4,16,32)]+[("timed",["--time-budget","0.12"])]:
            a,s=run(model,label,options)
            error=np.abs(a-ref)
            mse=np.mean(error**2)
            t=s["execution_s"]
            meet=bool(not reached and label!="timed" and mse<0.01)
            reached|=meet
            w.writerow([model,label,s["primary"]/(a.shape[0]*a.shape[1]),t,s["primary"]/t,s["counts"]["rays"]/t,mse,math.sqrt(mse),-10*math.log10(mse) if mse else "inf",meet])
            if label=="16":
                Image.fromarray(np.clip(error*4*255,0,255).astype(np.uint8)).save(dest/f"{model}-error4x.png")
            fp.flush()
