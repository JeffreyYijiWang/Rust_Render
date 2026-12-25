"""Prepare display images from the local Rust EXRs. No reference images are read."""
from pathlib import Path
import argparse, json, os, shutil, subprocess, zipfile
os.environ['OPENCV_IO_ENABLE_OPENEXR']='1'
import cv2
import numpy as np
from PIL import Image

root=Path('benchmarks/studies')
site=root/'site'
oidn=Path(os.environ.get('OIDN_DENOISE','target/oidn-tools/oidn-2.5.1.x64.windows/bin/oidnDenoise.exe'))
studies={
 'teapot':('Amber tea','Glass, liquid and wavelength-dependent absorption',1.0),
 'water':('Water and ice','Glass and nested water, ice and air boundaries',.72),
 'testball':('Coated copper','Absorbing clear layer over a rough conductor',1.05),
 'slab':('A ribbon of light','Two refractions onto a textured wooden receiver',1.15),
 'curved':('Scratched copper','Tangent-space scratches in industrial lighting',1.05),
 'kettle':('Brushed kettle','Brushed metal and dark plastic under Grace Cathedral',2.2),
 'shoes':('Silver shoes','Tiled Gaussian surface normals under sun and sky',1.4),
}

def process(name,root=root,site=site,exposure=None,save_raw=False,filmic=False):
    site.mkdir(parents=True,exist_ok=True)
    image=cv2.imread(str(root/(name+'.exr')),-1)
    assert image is not None and np.isfinite(image).all()
    meta=json.loads((root/(name+'.json')).read_text())
    assert image.shape==(meta['height'],meta['width'],3)
    scale = studies[name][2] if exposure is None else exposure
    if save_raw:
        display_image(image,scale,filmic).save(site/(name+'-reference.png'))
    if name!='slab':
        temp=Path('target')/('rt-'+name+'.pfm')
        clean=Path('target')/('clean-'+name+'.pfm')
        assert cv2.imwrite(str(temp),image)
        subprocess.run([oidn,'--hdr',temp,'-o',clean,'-q','high'],check=True)
        image=cv2.imread(str(clean),-1)
        assert np.isfinite(image).all()
    im=display_image(image,scale,filmic)
    im.save(site/(name+'.png'))
    im.save(site/(name+'.webp'),quality=96)
    print(name,im.size)

def display_image(image,scale,filmic=False):
    x=np.maximum(image*scale,0)
    if filmic:
        # Hejl–Burgess-Dawson already outputs display values. No extra gamma.
        x=np.maximum(x-.004,0)
        y=x*(6.2*x+.5)/(x*(6.2*x+1.7)+.06)
        return Image.fromarray((y[:,:,::-1]*255).astype('uint8'))
    # Compress bright reflections while keeping the midtones on a linear scale.
    y=np.where(x<.55,x,.55+.45*(1-np.exp(-np.maximum(x-.55,0)/.45)))
    srgb=np.where(y<=.0031308,12.92*y,1.055*y**(1/2.4)-.055)
    return Image.fromarray(np.rint(srgb[:,:,::-1]*255).astype('uint8'))

def publish():
    html="""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Surface studies · Rust renderer</title>
<style>
body{margin:0 auto;max-width:1152px;background:#17191a;color:#f6efe2;padding:5vw;font:16px/1.5 system-ui}
h1,h2{font:normal clamp(40px,6vw,80px)/1.1 Georgia,serif;margin:10px 0 18px}h2{font-size:30px}
header,footer{max-width:75ch}small,a{color:#edbc84}small{letter-spacing:.12em;text-transform:uppercase}
figure{margin:40px 0 0;border-top:1px solid #454543;padding-top:22px}
img{width:100%;height:auto;display:block}figcaption{display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap;color:#d5d0c7;padding-top:10px}
section{display:grid;grid-template-columns:repeat(2,1fr);gap:0 24px}figure.wide{grid-column:1/-1}
footer{color:#b8b5ab;margin-top:64px}details{margin:1em 0}summary{cursor:pointer}
@media(max-width:720px){section{display:block}}</style>
<header><small>Rust renderer &nbsp; / &nbsp; Seven scenes</small><h1>Surface studies</h1>
<p>Follow the reflections across a coated sphere, through glass and over fine scratches. Select an image to open its full-size PNG.</p></header><section>"""
    manifest={}
    for i,name in enumerate(studies):
        title,caption,scale=studies[name]
        m=json.loads((root/(name+'.json')).read_text())
        w,h=m['width'],m['height']
        manifest[name]=dict(**m,display_scale=scale,denoised=name!='slab',renderer='Rust sms_figures beauty')
        with Image.open(site/(name+'.png')) as im: assert im.size==(w,h)
        with Image.open(site/(name+'.webp')) as im:
            assert im.size==(w,h)
            im.load()
        assert m['scene']==name and m['triangles']>0
        cl='wide' if w!=h or name=='curved' else 'square'
        html+=f'<figure class="{cl}"><small>0{i+1} · {w} × {h} · {m["samples"]} spp</small><h2>{title}</h2><a href="{name}.png"><img src="{name}.webp" width="{w}" height="{h}" alt="{caption}"></a><figcaption><span>{caption}</span><a href="{name}.png">PNG</a></figcaption></figure>'
    html+='''</section><footer><h2>Production notes</h2><p>Rendered on the CPU by the Rust sms_figures example from imported meshes and textures. The slab uses filtered forward light tracing. Surface glints use sampled normal maps. Diffuse illumination, contact shadows and indirect reflections use approximations. These are visual studies and do not reproduce the original SMS estimator comparisons.</p>
<p>Intel Open Image Denoise was applied to six scenes. The slab uses the Rust irradiance filter alone. All images use individual exposure settings and a soft highlight roll-off.</p>
<details open><summary>Scene and asset credits</summary>
<p>Utah Teapot and Material Test Ball by Benedikt Bitterli. Glass of Water by aXel. CC0 scenes via <a href="https://benedikt-bitterli.me/resources/">Rendering Resources</a>.</p>
<p>Glint and slab scenes from <a href="https://github.com/tizian/specular-manifold-sampling">Zeltner, Georgiev and Jakob</a>. Shoes by Olesya Jakob. <a href="https://www.blendswap.com/blend/7656">Kettle by PrinterKiller</a>, CC BY, imported and rendered with brushed shading. Grace Cathedral by Paul Debevec. Industrial Pipe &amp; Valve 01 by HDRI Haven. Wood030 by CC0 Textures. Sun-sky panorama supplied with the scene.</p></details></footer></html>'''
    (site/'index.html').write_text(html,encoding='utf8')
    (site/'settings.json').write_text(json.dumps(manifest,indent=2))
    credits=site/'credits'
    for path in Path('target/study-assets').rglob('*'):
        if path.name in ('LICENSE','LICENSE.txt','README.md') and path.is_file():
            copy=credits/path.relative_to('target/study-assets')
            copy.parent.mkdir(parents=True,exist_ok=True)
            shutil.copyfile(path,copy)
    shutil.make_archive(str(root/'surface-studies'),'zip',site)
    with zipfile.ZipFile(root/'surface-studies.zip') as archive:
        assert archive.testzip() is None
        for name in studies:
            for ext in ['png','webp']:
                assert archive.read(f'{name}.{ext}')==(site/f'{name}.{ext}').read_bytes()

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('names',nargs='*')
    args=parser.parse_args()
    for name in args.names or studies: process(name)
    if not args.names: publish()
