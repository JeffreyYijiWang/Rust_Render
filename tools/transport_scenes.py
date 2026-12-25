"""Regenerate small transport fixtures from the repository root."""
import json
from pathlib import Path

def save(name, objects, materials, camera=None, env=None, sms=None):
    folder = Path("scenes/sms" if sms else "scenes/optics")
    folder.mkdir(parents=True, exist_ok=True)
    cam = dict(image_width=240, aspect_ratio=1.5, samples_per_pixel=32, max_depth=8,
               lookfrom=[0,2,7],lookat=[0,1,0],vfov=31,focus_dist=7)
    cam.update(camera or {})
    doc=dict(camera=cam,renderer=dict(integrator="mis",seed=42),background=[0,0,0],objects=objects,materials=materials)
    if env:doc["environment"]=dict(type="latlong",path="maps/"+env,rotation_y_degrees=0,sampling="importance")
    if sms:doc["sms"]=sms
    (folder/(name+".json")).write_text(json.dumps(doc,indent=2)+"\n")

def quad(q,u,v,m):return dict(type="quad",q=q,u=u,v=v,material=m)
def sphere(x,r,m,z=0):return dict(type="sphere",center=[x,r,z],radius=r,material=m)
def diffuse(*rgb):return dict(type="lambertian",albedo=rgb)
def light(*rgb):return dict(type="diffuse_light",emission=rgb,one_sided=True)
wax=dict(type="subsurface",method="photon_beam_diffusion",sigma_a=[.07,.32,.85],sigma_s=[2.5]*3,g=.12,eta=1.3,distance_scale=1)
mat=dict(wax=wax,gray=diffuse(.6,.6,.6),red=diffuse(.65,.08,.06),green=diffuse(.1,.45,.15),
         local=dict(type="disney",base_color=[.85,.4,.2],subsurface=1),
         glass=dict(type="dielectric",refractive_index=1.5),chrome=dict(type="metal",albedo=[.94]*3,fuzz=0),lamp=light(9,8,7))
floor=quad([-8,0,-8],[0,0,16],[16,0,0],"gray")
lamp=quad([-2,0,-2],[4,0,0],[0,3,0],"lamp")
balls=[sphere(-1.9,.85,"chrome"),sphere(0,.85,"gray"),sphere(1.9,.85,"glass")]
save("environment",[floor]+balls,{k:mat[k] for k in ("chrome","gray","glass")},env="studio.exr")
save("white",[quad([-20,-20,0],[40,0,0],[0,40,0],"gray")],dict(gray=mat["gray"]),env="white.hdr")
for m in ["wax","gray","local"]:save("backlit_"+m,[floor,lamp,sphere(0,1.2,m)],mat)
save("thickness",[floor,lamp]+[sphere(x,r,"wax") for x,r in [(-1.8,.25),(-.9,.52),(.85,1)]],mat)
save("cornell",[floor,quad([-3,0,-3],[6,0,0],[0,5,0],"gray"),quad([-3,0,-3],[0,5,0],[0,0,6],"red"),
    quad([3,0,-3],[0,0,6],[0,5,0],"green"),quad([-1,4,-1],[2,0,0],[0,0,2],"lamp"),
    sphere(-1,1,"wax"),sphere(1,.95,"jade")],dict(mat,jade=dict(wax,sigma_a=[.6,.12,.48])))
save("studio",[floor,sphere(-1.6,.85,"chrome",-1),sphere(0,1,"wax"),sphere(1.7,.65,"glass",1)],mat,dict(lens_radius=.21),env="studio.exr")
portrait=json.loads(Path("scenes/optics/studio.json").read_text())
portrait["environment"].update(intensity=.43,rotation_y_degrees=64)
portrait["materials"]["gray"]=diffuse(.105,.14,.21)
portrait["camera"].update(image_width=360,samples_per_pixel=256,lookfrom=[0,2.7,7],lookat=[0,.9,0],lens_radius=.095)
Path("scenes/optics/portrait.json").write_text(json.dumps(portrait,indent=2)+"\n")
targets=[floor]+[sphere(x,.55,m,z) for x,m,z in [(-1.45,"red",1.8),(0,"gray",0),(1.9,"green",-2)]]+[dict(type="sphere",center=[x,1.45,z],radius=.06,material="lamp") for x,z in [(-1.45,1.8),(0,0),(1.9,-2)]]
save("focus",targets,mat,dict(lens_radius=.4),env="studio.hdr")
for mode in ["three_ray","stochastic"]:
    save(mode,targets,mat,dict(lens_radius=.4,chromatic_aberration=dict(mode=mode,ior_rgb=[1.515,1.517,1.52],film_distance=.05)),env="studio.hdr")
grid=[quad([-5,-3,-.01],[10,0,0],[0,8,0],"gray")]
for i in range(-10,11):
    grid.extend([quad([i*.4,-3,0],[.025,0,0],[0,8,0],"lamp"),quad([-5,i*.4,0],[10,0,0],[0,.025,0],"lamp")])
for name,k in [("barrel",.12),("pincushion",-.075),("identity",0)]:
    save(name,grid,mat,dict(lookfrom=[0,1,7],distortion=dict(model="reference",kc1=k,kc2=0)))

cam=dict(lookfrom=[0,0,3],lookat=[0,0,0],vfov=48,image_width=144)
receiver=quad([-3,-2,0],[6,0,0],[0,4,0],"gray")
mirror=quad([-1,-1.6,4],[0,3.2,0],[3.5,0,0],"chrome")
emitter=quad([1.6,-.65,1],[1.3,0,0],[0,1.3,0],"lamp")
mats={k:mat[k] for k in ["gray","chrome","lamp","glass"]}
def suffix(name,items,casters,events):
    save(name,items,mats,cam,sms=dict(receiver=0,casters=casters,events=events,emitter=2,mode="sms_only",estimator="bernoulli",seed_strategy="guided_mixture",uniform_fraction=.25))
suffix("mirror",[receiver,mirror,emitter],[1],["reflect"])
for name,key in [("rough","beckmann_alpha"),("wave","wave_slope")]:
    save(name,[receiver,mirror,emitter],mats,cam,sms=dict(receiver=0,casters=[1],events=["reflect"],emitter=2,mode="sms_only",estimator="bernoulli",seed_strategy="guided_mixture",uniform_fraction=.5,**{key:.17}))
suffix("blocked",[receiver,mirror,emitter,quad([-5,-4,3.5],[10,0,0],[0,8,0],"gray")],[1],["reflect"])
orb=dict(type="sphere",center=[1.25,0,5],radius=1.35,material="chrome")
suffix("sphere",[receiver,orb,emitter],[1],["reflect"])
pane=quad([-4,-3,4],[0,6,0],[8,0,0],"glass")
back=quad([-4,-3,5],[8,0,0],[0,6,0],"glass")
source=quad([-.6,-.6,8],[0,1.2,0],[1.2,0,0],"lamp")
suffix("interface",[receiver,pane,source],[1],["enter"])
suffix("slab",[receiver,pane,source,back],[1,3],["enter","exit"])
suffix("glass",[receiver,dict(orb,center=[0,0,5],material="glass"),source],[1,1],["enter","exit"])
