"""Convert the seven supplied mesh studies. Extract scene assets only."""
from pathlib import Path
import json, math, re, sys, zipfile
import numpy as np
from xml.etree import ElementTree as ET
from import_sms import vec, transform, prop

base=Path('target/study-assets')
dest=Path('scenes/studies')
archives=['Glints_and_Caustics','material-testball','teapot-full']

def unpack(folder, names=archives):
    for stem in names:
        with zipfile.ZipFile(folder/(stem+'.zip')) as z:
            for entry in z.infolist():
                path=base/entry.filename
                if not path.resolve().is_relative_to(base.resolve()): raise ValueError(path)
                if path.suffix.lower() not in {'.xml','.obj','.exr','.hdr','.jpg','.txt','.md'} and path.name!='LICENSE':continue
                if path.name.startswith('TungstenRender'):continue
                path.parent.mkdir(parents=True,exist_ok=True)
                if not path.exists():path.write_bytes(z.read(entry))
                elif path.read_bytes()!=z.read(entry):raise ValueError(f'Changed asset {path}')

def frame(e):
    mat=e.find('./transform/matrix')
    if mat is None:return transform(e)
    m=vec(mat.get('value')).reshape(4,4)
    return m[:3,3],m[:3,:3]

def convert(path):
    text=re.sub(r'<!--.*?-->','',path.read_text(encoding='utf8'),flags=re.S)
    doc=ET.fromstring(text)
    defaults={d.get('name'):d.get('value') for d in doc.findall('default')}
    for e in doc.iter():
        for k,v in e.attrib.items():
            if v.startswith('$'):e.set(k,defaults[v[1:]])
    sensor=doc.find('sensor')
    p,m=frame(sensor)
    film=doc.find('.//film')
    w,h=[int(prop(film,k)) for k in ('width','height')]
    axis=prop(sensor,'fov_axis','x')
    fov=math.radians(float(prop(sensor,'fov')))
    vfov=math.degrees(2*math.atan(math.tan(fov/2)*(1 if axis in ('y','smaller') else h/w)))
    data=dict(version=1,source=path.as_posix(),camera=dict(eye=p,forward=m[:,2],right=-m[:,0],up=m[:,1],width=w,height=h,vfov=vfov),objects=[])
    integrator=doc.find("integrator")
    if integrator is not None and prop(integrator,"maxDepth") is not None:
        data["max_depth"]=int(prop(integrator,"maxDepth"))
    env=doc.find('emitter')
    if env is not None:
        data['sky']=dict(file=prop(env,'filename'),rotation=frame(env)[1],scale=float(prop(env,'scale',1)))
    refs={b.get('id'):b for b in doc.findall('bsdf')}
    def material(b):
        if b is None:return dict(kind='diffuse',color=[.5]*3)
        t=b.get('type')
        if t=='twosided':return material(b.find('bsdf'))
        if t=='normalmap':
            return dict(kind='glint',map=prop(b,'filename'),tiles=float(prop(b,'tiles',1)),metal=prop(b.find('bsdf'),'material','mirror'))
        if t=='coating':
            q=material(refs[b.find('ref').get('id')])
            q.update(kind='coating',thickness=float(prop(b,'thickness')),absorption=vec(prop(b,'sigmaA')),ior=float(prop(b,'intIOR')))
            return q
        if t=='roughconductor':
            return dict(kind=t,alpha=float(prop(b,'alpha')),eta=vec(prop(b,'eta')),k=vec(prop(b,'k')),color=vec(prop(b,'specularReflectance')))
        if t=='dielectric':
            return dict(kind=t,ior=float(prop(b,'intIOR',prop(b,'int_ior')))/float(prop(b,'extIOR',prop(b,'ext_ior',1))))
        if t not in ('diffuse','roughplastic'):raise ValueError(t)
        mat=dict(kind=t,color=vec(prop(b,'reflectance',prop(b,'diffuse_reflectance','0.5'))),alpha=float(prop(b,'alpha',0)))
        check=b.find("texture")
        if check is not None:mat.update(kind='checker',color=vec(prop(check,'color0')),other=vec(prop(check,'color1')),tiles=float(prop(check,'uscale')))
        bmp=b.find("spectrum[@type='bitmap']")
        if bmp is not None:mat.update(kind='wood',texture=prop(bmp,'filename'),tiles=float(bmp.find('transform/scale').get('x')))
        return mat
    for o in doc.findall('shape'):
        p,m=frame(o)
        ref=o.find('ref')
        mat=material(refs[ref.get('id')] if ref is not None else o.find('bsdf'))
        if o.find('medium') is not None:
            med=o.find('medium')
            mat.update(side=med.get('name'),absorption=vec(prop(med,'sigmaA')))
        if o.find('emitter') is not None:mat=dict(kind='light',color=vec(prop(o.find('emitter'),'radiance')))
        if o.get('type') not in ('obj','rectangle','cube'):raise ValueError(o.get('type'))
        if o.get('type')=='cube':mat['cube']=True
        if prop(o,'faceNormals')=='true':mat['face_normals']=True
        data['objects'].append(dict(mesh=prop(o,'filename'),p=p,matrix=m,**mat))
    return data

if __name__=='__main__':
    unpack(Path(sys.argv[1]) if len(sys.argv)>1 else Path.home()/'Downloads')
    dest.mkdir(exist_ok=True)
    for name,pattern in [('curved','curved.xml'),('kettle','kettle_sms.xml'),('shoes','shoes_sms.xml'),('slab','slab_sms.xml'),('water','glass-of-water/scene_v0.6.xml'),('testball','material-testball/scene_v0.6.xml'),('teapot','teapot-full/scene_v0.6.xml')]:
        path,=base.glob('**/'+pattern)
        data=convert(path)
        (dest/(name+'.json')).write_text(json.dumps(data,indent=2,default=lambda v:v.tolist(),allow_nan=False)+'\n')
        print(name,len(data['objects']),data['camera']['vfov'])
