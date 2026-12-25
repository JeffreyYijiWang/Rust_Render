"""Presentation only. All statistics are computed from untouched linear output."""
import hashlib, json, shutil
from pathlib import Path
import cv2
import numpy as np
from PIL import Image


def publish(out):
    site=out/'site'
    site.mkdir(exist_ok=True)
    sources={}
    def register(src, filename, method, setting, variants=(), strength=0):
        """Keep an unmodified Rust PNG next to its optional display derivatives."""
        if filename in sources:
            entry=sources[filename]
            assert entry['source']==src.relative_to(out).as_posix()
            entry['webp'].extend(variants)
            entry['bilateral_sigma_color'].update(dict.fromkeys(variants,strength))
            return
        shutil.copyfile(src,site/filename)
        sources[filename]=dict(
            producer="Rust · examples/sms_figures.rs",
            method=method,source=src.relative_to(out).as_posix(),
            sha256=hashlib.sha256(src.read_bytes()).hexdigest(),
            settings=setting,webp=list(variants),bilateral_sigma_color=dict.fromkeys(variants,strength))
    def export(name,src,denoise=0):
        im=Image.open(src).convert('RGB')
        if denoise:
            a=np.asarray(im)
            im=Image.fromarray(cv2.bilateralFilter(a,7,denoise,2))
        w,h=im.size
        im.save(site/(name+'.webp'),quality=96,method=6)
        im.thumbnail((480,480),Image.Resampling.LANCZOS)
        im.save(site/(name+'-sm.webp'),quality=94,method=6)
        if src.parent==out:
            method='Rust solver plot'
            setting=dict(scene='10_plane_notebook',smooth='10_plane_notebook_smoothed',
                         variant='plot',seed=data[0]['seed'],grid=300)
        else:
            rec=src.with_suffix('.json') if src.with_suffix('.json').exists() else out/'final/13_scene-layers-42.json'
            run=json.loads(rec.read_text())
            if 'layer_means' in run:
                run.update(variant='layers',grid=int(run['rays_per_light']**0.5))
            setting={k:run[k] for k in ('scene','variant','width','height','spp','seed','threads','grid','rays_per_light') if k in run}
            method={'web':'Rust forward light tracing','layers':'Rust shop lighting · partial',
                    'angle':'Rust SMS · angle difference','half':'Rust SMS · half-vector'}[run['variant']]
        register(src,'rust-'+src.name,method,setting,(name+'.webp',name+'-sm.webp'),denoise)
        return (w,h)

    data=json.loads((out/'solutions.json').read_text())
    dims={}
    for name,source,strength in [
        ('window','13_scene-layers-42',32),('sphere','8_sphere-angle-42',16),
        ('mirror','9_plane-web-42',16),('waves','9_sphere-web-42',14),
        ('gaussian','6_sphere_sms-web-42',14)]:
        dims[name]=export(name,out/'final'/(source+'.png'),strength)
    for mode in ['angle','half']:
        dims[mode]=export(mode,out/'final'/f'8_sphere-{mode}-42.png')
    for layer in ('ordinary','glints','single','multi'):
        dims[layer]=export(layer,out/'final'/f'13_scene-layers-42-{layer}.png')
    for name in ['solutions_map_normalmapped','solutions_map_smooth','twostage_seeds']:
        dims[name]=export(name,out/(name+'.png'))
    def card(key,caption):
        w,h=dims[key]
        original=next(k for k,v in sources.items() if key+'.webp' in v['webp'])
        method=sources[original]['method']
        return f'<figure><a href="{key}.webp"><img loading="lazy" src="{key}.webp" srcset="{key}-sm.webp 480w, {key}.webp {w}w" sizes="(max-width:650px) 94vw, 480px" width="{w}" height="{h}" alt="{caption}"></a><figcaption>{caption}<br>{method} · <a href="{original}">Original PNG</a></figcaption></figure>'
    def group(keys,n=2):
        return f'<div class="grid grid{n}">'+''.join(card(*k) for k in keys)+'</div>'
    roots=[len(r['roots']) for r in data]
    html="""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Light through glass · Rust rendering studies</title>
<style>
*{box-sizing:border-box}body{background:#131617;color:#f4f1e8;font:16px/1.55 system-ui;margin:auto;max-width:1024px;padding:4vw 24px}
header,section{padding:34px 0;border-top:1px solid #424849}small{color:#e4c087;letter-spacing:.14em;font-weight:600;text-transform:uppercase}
h1,h2{font:normal clamp(34px,5vw,58px)/1.12 Georgia,serif;margin:14px 0}h2{font-size:34px}
p{max-width:75ch;color:#c7cbc7}figure{margin:0}img{width:100%;height:auto;display:block;background:#202526}
a{color:#ebc78f}figcaption{padding-top:9px;font-size:14px;color:#d8d9d4}
.grid{display:grid;grid-template-columns:repeat(2,1fr);gap:22px;margin:22px 0}.grid3{grid-template-columns:repeat(3,1fr)}
@media(max-width:650px){.grid{grid-template-columns:1fr}body{padding:24px 14px}}
</style><header><small>Rust renderer &nbsp; / &nbsp; Optical studies</small><h1>Light through glass</h1>
<p>Every image on this page comes from our Rust renderer. The authors supplied the scene descriptions, meshes and textures. Mitsuba did not render any of these images.</p>
<p>Select an image for the WebP preview or choose <strong>Original PNG</strong> for the Rust output before website filtering. <a href="sources.json">Image sources and settings</a></p></header>
<section><small>Figure 08 &nbsp; / &nbsp; Specular manifold sampling</small><h2>One sphere, two constraints</h2>"""
    html+=group([('half','Half-vector · 128 samples per pixel'),('angle','Angle difference · 128 samples per pixel')])
    html+='<p>These two views use the same camera samples, area light and exposure. Each solver searches the glass surface for a point where the ray obeys Snell’s law. The half-vector control shows more sampling noise. Both previews preserve the original noise.</p>'
    html+='<p><a href="sphere.webp">Open the lightly filtered angle-difference image</a></p></section>'
    html+='<section><small>Figure 09 &nbsp; / &nbsp; Rust forward light tracing</small><h2>Reflection and refraction</h2>'
    html+=group([('mirror','Gold reflector · Gaussian normal map'),('waves','Glass sphere · wave normal map')])
    html+='<p>Each image traces 150,994,944 samples from the emitter via the surface onto the floor. A filtered irradiance grid resolves the light patterns independently of the manifold search.</p></section>'
    html+='<section><small>Figures 06 and 08 &nbsp; / &nbsp; Two Rust methods</small><h2>Distorted tiles</h2>'
    html+=group([('gaussian','Gaussian glass · refraction through mapped normals'),('sphere','Smooth glass · Figure 8 control')])
    html+='<p>Normal mapping changes both the view of the tiles and where light reaches them. The two scenes also use different light settings.</p></section>'
    html+='<section><small>Figure 10 &nbsp; / &nbsp; Newton convergence</small><h2>Where the search ends</h2>'
    html+=group([('solutions_map_normalmapped',f'Detailed · {roots[0]} discovered roots'),('solutions_map_smooth',f'Smooth · {roots[1]} discovered root'),('twostage_seeds',f'First stage · {roots[2]} distinct seeds')],3)
    html+='<p>Each cell represents a starting point on the reflector. Color identifies the nearest discovered solution direction. Black regions in the detailed map indicate failed solves. The green dots show starting points for the second stage.</p></section>'
    html+='<section><small>Figure 13 &nbsp; / &nbsp; Partial reconstruction</small><h2>The shop window</h2>'
    html+=card('window','Original shop meshes · 960 × 470 · 16 camera samples per pixel')
    html+=group([(k,t) for k,t in zip(['ordinary','glints','single','multi'],['Direct and environment lighting','Approximate glints','Single reflection','Two refractions'])])
    html+='<p>Rust traces the shop’s original triangle meshes, estimates glints with rough specular highlights and traces light forward through the glass and off the gold. The full mesh SMS and glint solvers from the paper remain unimplemented here.</p></section>'
    html+='<footer><p>Display images use fixed sRGB exposure. The showcase images have a light edge-preserving filter. The solver pair, plots and isolated passes omit that filter. All renders were made in Rust.</p><p>Scenes from <a href="https://github.com/tizian/specular-manifold-sampling/tree/1f0e40342a8760450d5aa6202ea096feaa70256a/results">Zeltner, Georgiev and Jakob · Specular Manifold Sampling</a>. See the source folders for asset credits.</p></footer></html>'
    html=html.replace('<footer>', '<footer><p>Shop scene by Olesya Jakob, featuring Ernst Haeckel’s <i>Hexactinellae</i> and the Leadenhall Market environment from HDRI Haven. Tile texture from CC0 Textures. Gaussian maps follow Eric Heitz’s procedural Beckmann surfaces. Wave map from Blender’s Ocean modifier.</p>')
    if (out/'panels').exists():
        extra='<section><small>Technical appendix</small><h2>How the estimators compare</h2><details><summary>Show the 8-sample comparisons</summary><p>These 192 × 192 diagnostic images preserve the noise and lost energy of short runs. A cut means a branch failed to repeat in 4,096 trials and its contribution was dropped. The unique-root variants are biased and use 16 trials.</p>'
        for scene,title in [('9_plane','Figure 9 · Gold'),('9_sphere','Figure 9 · Glass'),('6_sphere_sms','Figure 6 · Sequence')]:
            extra+='<h3>'+title+'</h3><div class="panels">'
            modes=[('angle','Angle · one stage'),('two','Angle · two stages')]
            if scene.startswith('6'):
                modes=[('mnee','MNEE'),('mnee-biased','Biased MNEE'),('half','Half-vector')]+modes+[('unique-half','Unique · half-vector'),('unique-angle','Unique · angle'),('unique-two','Unique · two stages'),('pt','Filtered PT')]
            for mode,label in modes:
                name=('6_sphere_pt' if mode=='pt' else scene)+'-'+mode+'-42'
                rec=json.loads((out/'panels'/(name+'.json')).read_text())
                cuts=rec['stats']['truncated']
                register(out/'panels'/(name+'.png'),name+'.png','Rust · '+label,
                         {k:rec[k] for k in ('scene','variant','width','height','spp','threads','seed','mode')})
                extra+=f'<figure><img loading="lazy" width="192" height="192" src="{name}.png" alt="{label}"><figcaption>{label}<br>{cuts:,} cuts</figcaption></figure>'
            extra+='</div>'
        extra+='</details></section>'
        html=html.replace('<footer>',extra+'<footer>').replace('</style>', '.panels{display:grid;grid-template-columns:repeat(auto-fit,minmax(152px,192px));gap:20px}summary{color:#ebc78f;cursor:pointer}</style>')
    (site/'sources.json').write_text(json.dumps(sources,indent=2,ensure_ascii=False),encoding='utf8')
    (site/'index.html').write_text(html,encoding='utf8')
    (site/'sizes.json').write_text(json.dumps(dims,indent=2))
    shutil.make_archive(str(out/'sms-web'),'zip',site)
