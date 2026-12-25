"""Stage the supplied Blender OBJ and PLT PLY scenes as triangle streams."""
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile
import argparse, io, json, math, re
import numpy as np
from PIL import Image
from import_sms import transform, prop, vec

assets=Path("target/optical")
dest=Path("scenes/studies")

def write(name, camera, objects, depth, **lighting):
    doc=dict(transport="optical_gpu", camera=camera,objects=objects,
             geometry=str((assets/(name+".bin")).as_posix()),max_depth=depth,**lighting)
    (dest/(name+".json")).write_text(json.dumps(doc,indent=2,default=lambda v:v.tolist())+"\n")

def camera(eye,right,up,forward,w,h,fov):
    return dict(eye=eye,right=right,up=up,forward=forward,width=w,height=h,
                vfov=math.degrees(2*math.atan(math.tan(fov/2)*h/w)))

def glasslab(z):
    d=json.loads(z.read('GlassLab/scene.json'))
    c=d['camera']
    x,y,f=np.array(c['matrix_world'])[:3,:3].T
    cam=camera(c['position'],x,y,-f,*c['resolution'],c['horizontal_fov_radians'])
    lights=[]
    for l in d['lights']:
        u,v,_=np.array(l['matrix_world'])[:3,:3].T
        w,h=l['dimensions']
        lights.append(dict(p=l['position'],u=u*w/2,v=-v*h/2,
                           le=np.array(l['color'])*l['blender_power_watts']/(math.pi*w*h)))
    p,uv,n=[],[],[]
    objs=[]
    with (assets/'glasslab.bin').open('wb') as out:
        for line in z.read('GlassLab/'+d['mesh']).decode().splitlines():
            a=line.split()
            if not a: continue
            if a[0]=='o': name=a[1]
            elif a[0]=='usemtl':
                objs.append(dict(name=name,triangles=0,**d['materials'][a[1]]))
            elif a[0] in ('v','vt','vn'):
                {'v':p,'vt':uv,'vn':n}[a[0]].append(list(map(float,a[1:])))
            elif a[0]=='f':
                assert len(a)==4
                for vert in a[1:]:
                    i,j,k=[int(x)-1 if x else None for x in vert.split('/')]
                    out.write(np.array(p[i]+n[k]+(uv[j] if j is not None else [0,0]),'<f4').tobytes())
                objs[-1]['triangles']+=1
    sms=dict(receiver="Receiver",casters=[o["name"] for o in objs if o["name"].startswith("Optical_ball")])
    write('glasslab',cam,objs,24,lights=lights,background=d['environment'],indirect_emitter_limit=6,display_exposure=.72,sms=sms)

def bike(z,sky):
    root=ET.fromstring(z.read('bikescene/scene_plt.xml'))
    c=root.find('sensor')
    eye,m=transform(c)
    cam=camera(eye,-m[:,0],m[:,1],m[:,2],1600,900,math.radians(float(prop(c,'fov'))))
    refs={e.get('id'):e for e in root.findall('bsdf')}
    textures={}
    def bitmap(t):
        if t is None:return None
        name=prop(t,'filename')
        if name not in textures:
            im=Image.open(io.BytesIO(z.read('bikescene/'+name))).convert('RGB')
            im.thumbnail((1024,1024),Image.Resampling.LANCZOS)
            path=assets/f"tex{len(textures)}.png"
            im.save(path)
            textures[name]=path.as_posix()
        return textures[name]
    def material(e):
        kind=e.get('type')
        if kind in ['twosided','normalmap','coated_conductor']:
            mat=material(e.find('bsdf'))
            if kind=='normalmap':mat['normal']=bitmap(e.find('texture'))
            if kind=='coated_conductor':mat['coated']=True
            return mat
        ismetal=kind in ('grating','conductor')
        key='specularReflectance' if ismetal else 'reflectance'
        tex=bitmap(e.find(f"texture[@name='{key}']"))
        rgb=vec(prop(e,key) or '1')
        if ismetal:
            rgb*=np.array([.95,.64,.54] if prop(e,'material')=='Cu' else [.91,.92,.92])
        return dict(type=kind, rgb=rgb,texture=tex,metallic=int(ismetal),
                    roughness=float(prop(e,'roughness',.2 if ismetal else 1)),
                    ior=float(prop(e,'intIOR',1.5))/float(prop(e,'extIOR',1)))
    objs=[]
    with (assets/'bicycle.bin').open('wb') as out:
        for e in root.findall('shape'):
            name=prop(e,'filename')
            raw=z.read('bikescene/'+name)
            header,b=raw.split(b'end_header\n',1)
            nv,nf=[int(re.search(b'element '+k+b' (\\d+)',header)[1]) for k in [b'vertex',b'face']]
            columns=header.count(b'property float')
            assert b'binary_little_endian' in header and columns in [6,8]
            verts=np.frombuffer(b,'<f4',nv*columns).reshape(nv,columns)
            if columns==6:verts=np.pad(verts,((0,0),(0,2)))
            tris=np.frombuffer(b,[('size','u1'),('ids','<i4',3)],nf,offset=nv*columns*4)
            assert (tris['size']==3).all()
            out.write(verts[tris['ids']].tobytes())
            mat=e.find('bsdf')
            if mat is None:mat=refs[e.find('ref').get('id')]
            objs.append(dict(name=name,triangles=nf,**material(mat)))
    sun=root.find("emitter[@type='directional']")
    env=root.find("emitter[@type='envmap']")
    write('bicycle',cam,objs,int(prop(root.find('integrator'),'maxDepth')),display_exposure=.7,
          sun=dict(direction=vec(prop(sun,'direction')),scale=float(prop(sun,'scale'))),
          sky=dict(file=sky.as_posix(),scale=float(prop(env,'scale'))))
if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--archives',type=Path,default=Path.home()/'Downloads')
    parser.add_argument('--sky',type=Path,default=Path('scenes/brdf/kloppenheim_06_4k.hdr'))
    args=parser.parse_args()
    assets.mkdir(parents=True,exist_ok=True)
    dest.mkdir(parents=True,exist_ok=True)
    with ZipFile(args.archives/'GlassLab.zip') as z:glasslab(z)
    with ZipFile(args.archives/'2023rtplt_scenes.zip') as z:bike(z,args.sky)
