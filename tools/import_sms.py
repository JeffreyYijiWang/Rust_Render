"""Import the pinned SMS subset. No code from the archive is executed."""
from pathlib import Path
import argparse,json,math,re,hashlib,zipfile
from xml.etree import ElementTree as ET
from xml.parsers import expat
import numpy as np

def vec(x):
    a=[float(v) for v in x.replace(","," ").split()]
    return np.array(a*3 if len(a)==1 else a)
def unit(x): return x/np.linalg.norm(x)
def xyz(n,d=0): return np.array([float(n.get(k,d)) for k in "xyz"])
def transform(e):
    m=np.eye(3); p=np.zeros(3)
    for v in e.findall("./transform/*"):
        if v.tag=="lookat":
            p=vec(v.get("origin"));z=unit(vec(v.get("target"))-p)
            x=unit(np.cross(vec(v.get("up")),z))
            m=np.column_stack((x,np.cross(z,x),z)); continue
        if v.tag=="translate": p+=xyz(v);continue
        if v.tag=="scale": r=np.diag(xyz(v,1))
        elif v.tag=="rotate":
            a=math.radians(float(v.get("angle")));x,y,z=unit(xyz(v))
            k=np.array([[0,-z,y],[z,0,-x],[-y,x,0]])
            r=np.eye(3)+math.sin(a)*k+(1-math.cos(a))*k@k
        else: raise ValueError(v.tag)
        p=r@p;m=r@m
    return p,m

tags=set("scene default float integer boolean string rgb spectrum point transform scale translate rotate lookat ref sampler:independent sensor:perspective film:hdrfilm rfilter:gaussian integrator:path integrator:path_filtered_ss integrator:path_sms_ss integrator:path_filtered_teaser integrator:path_sms_teaser shape:rectangle shape:sphere shape:obj bsdf:blendbsdf bsdf:normalmap bsdf:diffuse bsdf:dielectric bsdf:conductor bsdf:roughconductor bsdf:roughplastic bsdf:roughdielectric bsdf:mask emitter:area emitter:spot emitter:envmap emitter:point spectrum:bitmap".split())
properties=set("""alpha biased biased_mnee caustic_bouncer caustic_caster_multi caustic_caster_single
caustic_emitter_multi caustic_emitter_single caustic_receiver caustics_biased caustics_bounces
caustics_enabled caustics_halfvector_constraints caustics_max_iterations caustics_max_trials
caustics_mnee_init caustics_solver_threshold caustics_twostage caustics_uniqueness_threshold
center cutoff_angle diffuse_reflectance disable_reflected_emitters far_clip filename fov fov_axis
glint_diff_scale_factor_clamp glints_biased glints_enabled glints_max_iterations glints_max_trials
glints_solver_threshold glints_uniqueness_threshold glinty halfvector_constraints height intensity
lean_fallback lean_fallback_alpha material max_depth max_iterations max_trials mnee_init
multi_caustic_bounces near_clip non_sms_paths_enabled opacity pixel_format position radiance
radius raw reflectance res_h res_w sample_count samples_per_pass scale solver_threshold spp tiles
timeout to_uv to_world twostage uniqueness_threshold use_slopes weight width""".split())

def read(path):
    text=re.sub(r'<!--.*?-->',lambda m:"\n"*m.group().count("\n"),path.read_text(encoding="utf8"),flags=re.S)
    if "<!" in text: raise ValueError("Declarations disabled")
    parser=expat.ParserCreate()
    def check(k,a):
        tag=k+(":"+a["type"] if "type" in a else "")
        if tag not in tags: raise ValueError(f"{path}:{parser.CurrentLineNumber} unsupported {tag}")
        if 'name' in a and a['name'] not in properties:
            raise ValueError(f"{path}:{parser.CurrentLineNumber} unsupported property {a['name']}")
    parser.StartElementHandler=check
    parser.Parse(text,True)
    doc=ET.fromstring(text)
    defaults={e.get("name"):e.get("value") for e in doc.findall("default")}
    for e in doc.iter():
        for k,s in e.attrib.items():
            if s.startswith("$"): e.set(k,defaults[s[1:]])
        if e.get("name")=="filename":
            asset=(path.parent/e.get("value")).resolve()
            if not asset.is_relative_to(path.parent.resolve()) or not asset.is_file(): raise ValueError(asset)
    return doc,defaults
def prop(e,k,d=None):
    item=e.find(f"./*[@name='{k}']")
    return item.get("value",d) if item is not None else d
def attrs(e):return {a.get("name"):a.get("value") for a in e if a.get("name") and a.get("value")}
def convert(path):
    doc,defaults=read(path)
    sensor=doc.find('sensor');eye,m=transform(sensor)
    film=doc.find('.//film')
    w,h=int(prop(film,'width')),int(prop(film,'height'))
    axis=prop(sensor,"fov_axis")
    scale=h/(max(w,h) if axis=="larger" else min(w,h))
    vfov=math.degrees(2*math.atan(scale*math.tan(math.radians(float(prop(sensor,"fov"))/2))))
    integ=doc.find("integrator")
    cfg=attrs(integ)
    data=dict(version=1,source=path.as_posix(),defaults=defaults,integrator=integ.get("type"),options=cfg,
              camera=dict(eye=eye,forward=m[:,2],right=-m[:,0],up=m[:,1],vfov=vfov,width=w,height=h,
              clip=[float(prop(sensor,'near_clip',.01)),float(prop(sensor,'far_clip',1e4))],
              sampler=doc.find(".//sampler").get("type"),spp=int(prop(doc.find(".//sampler"),"sample_count"))),
              ior=1.5046/1.000277,objects=[],lights=[])
    refs={b.get("id"):b for b in doc.findall('bsdf')}
    for shape in doc.findall("shape"):
        p,m=transform(shape)
        b=shape.find("bsdf")
        if shape.find("ref") is not None: b=refs[shape.find("ref").get("id")]
        flags=[x.get("name") for x in shape.findall("boolean") if x.get("value")=="true"]
        o=dict(kind=shape.get("type"),p=p,u=m[:,0],v=m[:,1],flags=flags)
        if o["kind"]=="sphere":
            if shape.find('point') is not None:o['p']=xyz(shape.find('point'))
            o['radius']=float(prop(shape,"radius",np.linalg.norm(m[:,0])))
        if o["kind"]=="obj":o["mesh"]=prop(shape,"filename")
        a=shape.find('emitter')
        if a is not None:
            o["flags"]+= [x.get("name") for x in a.findall("boolean") if x.get("value")=="true"]
            o['le']=vec(prop(a,'radiance'))
        if b is not None:
            o['layers']=[s.get('type') for s in b.iter('bsdf')]
            o['bsdf']=ET.tostring(b,encoding='unicode').strip()
            for item in b.iter():
                k=item.get('name');v=item.get('value')
                if k in ('diffuse_reflectance','reflectance') and v:o["base"]=vec(v)
                if item.get("type")=="bitmap":
                    slot="mask" if k=='opacity' else 'texture'
                    o[slot]=prop(item,"filename")
                    o["repeat"]=float(transform(item)[1][0,0])
                if item.get("type")=="normalmap":
                    o["normal"]=prop(item,"filename");o["tiles"]=float(prop(item,"tiles",1))
                if k in ("alpha","weight"):o[k]=float(v)
                if k=="material":o["metal"]=v
        else:o['layers']=['diffuse']
        data["objects"].append(o)
    for e in doc.findall('emitter'):
        p,m=transform(e)
        if e.find("point") is not None:p=xyz(e.find("point"))
        data["lights"].append(dict(kind=e.get('type'),p=p,d=m[:,2],color=vec(prop(e,'intensity',prop(e,'scale','1'))),angle=float(prop(e,'cutoff_angle',180)),properties=attrs(e),rotation=m))
    return data
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("archive",type=Path,nargs="?",default=Path.home()/"Downloads/SMS_Figures_6_8_9_10_13.zip")
    args=parser.parse_args()
    root=Path("target/sms-kit/SMS")
    with zipfile.ZipFile(args.archive) as z:
        for f in z.infolist():
            if f.is_dir():continue
            p=root.parent/f.filename
            if not p.resolve().is_relative_to(root.resolve()): raise ValueError(f.filename)
            if not p.exists():
                p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(z.read(f))
            elif p.read_bytes()!=z.read(f):raise ValueError(f"Refusing to overwrite {p}")
    for line in (root/'SHA256SUMS').read_text().splitlines():
        digest,s=line.split('  ',1)
        if hashlib.sha256((root/s).read_bytes()).hexdigest()!=digest:raise ValueError(s)
    dest=Path("scenes/sms_figures");dest.mkdir(exist_ok=True)
    manifest={}
    for fig in ("8","9","6","10","1_13"):
        for path in sorted((root/'results').glob(f"Figure_{fig}_*/*.xml")):
            data=convert(path)
            name=fig.split('_')[-1]+'_'+path.stem
            data["name"]=name
            (dest/(name+".json")).write_text(json.dumps(data,indent=2,default=lambda x:x.tolist(),allow_nan=False)+"\n")
            manifest[name]=dict(source=path.as_posix(),sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                objects=len(data["objects"]),lights=len(data["lights"])+sum('le' in o for o in data["objects"]),
                integrator=data["integrator"],features=sorted({o['kind'] for o in data['objects']} |
                    {b for o in data['objects'] for b in o['layers']} | {e['kind'] for e in data['lights']}),
                overrides=("Partial forward-lighting approximation, no teaser SMS/PT" if fig=="1_13" else
                           "Explicit CLI preset, angle_difference except half-vector controls. CLI overrides film width, samples and trials."))
    (dest/"manifest.json").write_text(json.dumps(manifest,indent=2)+"\n")
    print("Imported",len(manifest),"fixtures")
if __name__=="__main__": main()
