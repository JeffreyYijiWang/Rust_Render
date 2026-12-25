"""Reproduce the release comparisons and website. Run from the repository root."""
import argparse, os, subprocess, json, math, statistics, shutil
from pathlib import Path
os.environ['OPENCV_IO_ENABLE_OPENEXR']='1'
import cv2
import numpy as np
from PIL import Image

out=Path('benchmarks/sms_figures')
exe=Path(os.environ.get('CARGO_TARGET_DIR','target'))/'release/examples/sms_figures.exe'
cases={'8_sphere':['half','angle'],'9_plane':['angle','two'],'9_sphere':['angle','two'],
       '6_sphere_sms':['mnee','mnee-biased','half','angle','two','unique-half','unique-angle','unique-two'],
       '6_sphere_pt':['pt']}
def render(folder,scene,mode,w,spp,seed=42,grid=2048,cap=10000000):
    subprocess.run([exe,scene,mode,'--width',str(w),'--spp',str(spp),'--seed',str(seed),
                    '--grid',str(grid),'--cap',str(cap),'--out',folder],check=True,stdout=subprocess.DEVNULL)
    return folder/f'{scene}-{mode}-{seed}'

def measure(budget,scene,mode,spp):
    samples=[];times=[];cut=[];values=[]
    for seed in (42,43,44):
        file=render(out/budget,scene,mode,48,spp,seed,cap=512)
        data=json.loads(file.with_suffix('.json').read_text())
        times.append(data['seconds'])
        cut.append(data['stats']['truncated'])
        x=cv2.imread(str(file.with_suffix('.exr')),-1).astype(float)
        assert np.isfinite(x).all()
        samples.append(x)
        values.append(x.mean())
    record=dict(protocol=budget,scene=scene,mode=mode,spp=spp,seconds=statistics.mean(times),
                seconds_all=times,mean=statistics.mean(values),image_mean_se=statistics.stdev(values)/math.sqrt(3),
                pixel_variance=np.var(samples,axis=0,ddof=1).mean(),cut=sum(cut))
    print(scene,mode,spp,round(record['seconds'],3),flush=True)
    return record

def bench():
    records=[]
    for scene,modes in cases.items():
        for mode in modes:
            records.append(measure('fixed',scene,mode,2))
    for r in records.copy():
        target=.65
        row=r
        for _ in range(3):
            spp=max(1,min(8192,round(target*row['spp']/row['seconds'])))
            row=measure('timed',r['scene'],r['mode'],spp)
            row['target_seconds']=target
            row['within_20_percent']=abs(row['seconds']-target)<=.2*target
            if row['within_20_percent']: break
        records.append(row)
    (out/'measurements.json').write_text(json.dumps(records,indent=2))

def panels():
    for scene,modes in cases.items():
        if scene=='8_sphere': continue
        for mode in modes:
            render(out/'panels',scene,mode,192,8,cap=4096)
            print(scene,mode,flush=True)

def finals():
    for mode in ('angle','half'):
        render(out/'final','8_sphere',mode,960,128)
    for scene in ('8_sphere','9_plane','9_sphere','6_sphere_sms'):
        render(out/'final',scene,'web',960,64,grid=12288)
    render(out,'10_plane_notebook','plot',300,1,0)
    render(out/'final','13_scene','layers',960,16,grid=2048)
    for suffix in ('sms','pt'):
        render(out/'final','13_scene_comparison_'+suffix,'layers',480,4,grid=512)

if __name__=='__main__':
    action=argparse.ArgumentParser()
    action.add_argument('action',choices=['bench','final','site','panels'])
    name=action.parse_args().action
    if name=='bench': bench()
    elif name=='final': finals()
    elif name=='panels': panels()
    else:
        from sms_site import publish
        publish(out)
