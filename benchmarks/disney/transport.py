"""White-environment validation through production MIS, direct and BSDF dispatch."""
from pathlib import Path
import json, sys, subprocess, os
os.environ["OPENCV_IO_ENABLE_OPENEXR"]="1"
import numpy as np
import cv2
out=Path("benchmarks/disney")
tmp=Path("target/disney-white")
tmp.mkdir(exist_ok=True)
assert cv2.imwrite(str(tmp/"white.exr"),np.ones((4,8,3),np.float32))
data={}
for name,params,q in [
    ("lambert",dict(type="lambertian",albedo=[.6,.3,.1]),[.6,.3,.1]),
    ("plastic",{},[.6402406636,.3387862427,.1378166287]),
    ("metal",dict(metallic=1,anisotropic=.7,roughness=.62),[.429427129,.215208632,.072396301]),
    ("coat",dict(clearcoat=1,clearcoat_gloss=0),[.648779986,.347325565,.146355951])]:
    mat=params if name=="lambert" else dict(type="disney",base_color=[.6,.3,.1],**params)
    for mode in ["mis","direct","path"]:
        scene=dict(camera=dict(lookfrom=[.6,0,.8],lookat=[0,0,0],vfov=.000001,image_width=32,aspect_ratio=1,samples_per_pixel=128,max_depth=2),
                   environment=dict(type="latlong",path="white.exr",sampling="importance"),
                   renderer=dict(integrator=mode),materials={"subject":mat},
                   objects=[dict(type="quad",q=[-2,-2,0],u=[4,0,0],v=[0,4,0],material="subject")])
        path=tmp/(name+mode+".json")
        path.write_text(json.dumps(scene))
        raw=tmp/"sample.f32"
        info=json.loads(subprocess.check_output([sys.argv[1],str(path),"32","128","311","6",str(raw)]))
        pixels=np.fromfile(raw,dtype="<f4").astype(float).reshape(1024,3)
        mean=pixels.mean(0)
        se=pixels.std(axis=0,ddof=1)/32
        passed=bool((np.abs(mean-q)<=5*se+3e-6).all() and (se<.01*np.array(q)).all())
        data[name+"-"+mode]=dict(mean=mean.tolist(),se=se.tolist(),target=q,passed=passed,run=info)
        print(name,mode,passed,mean,flush=True)
(out/"white.json").write_text(json.dumps(data,indent=2))
assert all(d["passed"] for d in data.values())
