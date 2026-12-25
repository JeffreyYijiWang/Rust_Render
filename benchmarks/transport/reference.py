"""Record independent filtered means for the SMS fixtures."""
import json
from pathlib import Path
import subprocess
import numpy as np
with Path("benchmarks/transport/references.jsonl").open("w") as f:
    for name in ["mirror","sphere","wave","rough","slab","glass","interface"]:
        raw=Path("target",f"{name}-reference28.bin")
        cmd=["target/engine/release/examples/transport.exe",f"scenes/sms/{name}.json","24","4096","71","2",str(raw),"filtered_pt"]
        r=json.loads(subprocess.check_output(cmd,text=True).strip().splitlines()[-1])
        x=np.fromfile(raw,"<f4").astype(float).reshape(16,24,3)
        raw.unlink()
        r.update(name=name,mean=x.mean(),roi=x[4:12,6:18].mean())
        print(json.dumps(r),file=f,flush=True)
        print(name,r["mean"],flush=True)
with Path("benchmarks/transport/dielectric.jsonl").open("w") as f:
    for name in ["interface","slab","glass"]:
        for seed in [101,202,303,404]:
            raw=Path("target",f"{name}-sms28.bin")
            cmd=["target/engine/release/examples/transport.exe",f"scenes/sms/{name}.json","24","64",str(seed),"2",str(raw),"sms_only"]
            r=json.loads(subprocess.check_output(cmd,text=True).strip().splitlines()[-1])
            x=np.fromfile(raw,"<f4").astype(float).reshape(16,24,3)
            raw.unlink()
            r.update(name=name,mean=x.mean(),roi=x[4:12,6:18].mean())
            print(json.dumps(r),file=f,flush=True)
            print(name,seed,r["mean"],r["stats"]["sms"]["max_repeats"],flush=True)
