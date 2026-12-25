"""Import the two room archives and build a three-light portrait rig."""
from pathlib import Path
import argparse,json,shutil
import numpy as np
from import_studies import unpack,base,dest,convert
from import_sms import unit

def write(name,scene):
    (dest/(name+'.json')).write_text(json.dumps(scene,default=lambda v:v.tolist(),indent=2)+'\n')

def portrait(name,folder):
    is_ajax=name=='ajax'
    eye=np.array([-65.6055,47.5762,24.3583] if is_ajax else [-2.3,2.95,5.0])
    at=np.array([-64.8161,47.2211,23.8576] if is_ajax else [-.07,.91,0])
    up=np.array([.299858,.934836,-.190177] if is_ajax else [0,1,0])
    f=unit(at-eye)
    r=unit(np.cross(f,up))
    u=np.cross(r,f)
    camera=dict(eye=eye,forward=f,right=r,up=u,vfov=30,width=768,height=768,focus_dist=800 if is_ajax else float(np.linalg.norm(eye-at)))
    center=np.array([0,18,-17]) if is_ajax else np.array([0,.91,0])
    radius=18 if is_ajax else 1.1
    rig=[]
    for offset,size,power in [((-1.6,1.65,1.7),.86,[70,58,46]),((1.8,.45,1),.95,[14,20,30]),((.9,1.2,-1.45),.64,[65,76,94])]:
        x,y,z=offset
        p=center+radius*(r*x+u*y-f*z)
        axis=unit(center-p)
        horizontal=unit(np.cross([0,1,0],axis))
        rig.append(dict(p=p,u=horizontal*size*radius,v=np.cross(axis,horizontal)*size*radius,le=power))
    objects=[dict(mesh=n+'.obj',matrix=np.diag([1000,1,1000]) if n=='plane' else np.eye(3),p=[0,0,.0] if is_ajax or n=='plane' else [0,.0385,0],kind='diffuse',color=[.2]*3) for n in (name,'plane')]
    return dict(version=1,camera=camera,source=(folder/(name+'.obj')).as_posix(),objects=objects,transport='portrait',lights=rig,background=5,exposure=.235,image_samples=10)

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--meshes',type=Path,default=Path.home()/'OneDrive/Documents/GitHub/dirt-s26-JeffreyYijiWang/scenes/meshes')
    parser.add_argument('--archives',type=Path,default=Path.home()/'Downloads')
    args=parser.parse_args()
    dest.mkdir(exist_ok=True)
    meshes=base/'portraits'
    meshes.mkdir(parents=True,exist_ok=True)
    for name in ['ajax','dragon','plane']:
        shutil.copyfile(args.meshes/(name+'.obj'),meshes/(name+'.obj'))
    for name in ['ajax','dragon']:
        write(name,portrait(name,meshes))
    rooms=['water-caustic','veach-bidir']
    unpack(args.archives,rooms)
    for name in rooms:
        d=convert(base/name/'scene_v0.6.xml')
        d.update(transport='photon',exposure=1.0)
        write(name,d)
