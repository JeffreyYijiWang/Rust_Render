"""Package the Rust BRDF audit without distributing database binaries."""
import csv, json, shutil
from pathlib import Path
from collections import defaultdict
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from disney_grid import label, font

root=Path('target/merl-export')
site=Path('benchmarks/disney/merl')
site.mkdir(exist_ok=True)
cases=json.loads((root/'manifest.json').read_text())['cases']
materials={r['id'][5:]:root/r['folder'] for r in cases if r['model']=='measured'}
assert len(materials)==100
names=sorted(materials)
red=[root/r['folder'] for r in cases if r['id'].startswith('fig17/roughness/')]
fabrics=['black-fabric','blue-fabric','green-fabric','pink-fabric2','red-fabric2','white-fabric']
typeface=font(['timesi.ttf','DejaVuSerif-Italic.ttf'],23)
def sheet(paths,labels,cols,key,filename):
    s=160
    margin=20
    step=180
    rows=(len(paths)+cols-1)//cols
    im=Image.new('RGB',(cols*step+margin,rows*step+margin+(34 if labels else 0)),(128,)*3)
    draw=ImageDraw.Draw(im)
    for i,p in enumerate(paths):
        x=margin+(i%cols)*step
        y=margin+(i//cols)*step
        cell=Image.open(p/(key+'.png')).convert('RGB')
        assert cell.size==(s,s)
        if key=='sphere':
            # Use the rendered disk only. Replace constant gray outside with chart paper.
            v=(2*(np.arange(s)+.5)/s-1)*1.04
            a=np.asarray(cell).copy()
            a[v[:,None]**2+v[None,:]**2>=1]=128
            cell=Image.fromarray(a)
        im.paste(cell,(x,y))
        if labels:draw.text((x+80,y+181),labels[i],fill='#161616',font=typeface,anchor='mm')
    im.save(site/(filename+'.png'))
    im.save(site/(filename+'.webp'),quality=97)
for key,slug in [('total','slices'),('sphere','spheres')]:
    sheet([materials[n] for n in names],None,13,key,'merl-'+slug)
    sheet([materials[n] for n in fabrics],fabrics,6,key,'fabric-'+slug)
for key in ('total','diffuse','primary'):
    sheet(red,[f'{i/5:.1f}' for i in range(6)],6,key,'roughness-'+key)
label(1600,'target/disney-outdoors.png',site/'disney.png')
Image.open(site/'disney.png').save(site/'disney.webp',quality=96)
# Recovered from the v3 PDF paths. See tools/check_figure10.py.
profiles=defaultdict(list)
for row in csv.DictReader((root/'merl.csv').open()):
    profiles[row['material']].append(np.mean([float(row[k]) for k in 'rgb']))
angle=np.arange(90)
f=(1-np.cos(np.deg2rad(angle)))**5
svg=['<svg xmlns="http://www.w3.org/2000/svg" width="1100" height="640" viewBox="0 0 1100 640"><rect width="100%" height="100%" fill="white"/><defs><clipPath id="area"><rect x="84" y="55" width="968" height="515"/></clipPath></defs><g font-family="Georgia,serif" font-size="21">']
for i in range(6):
    y=570-103*i
    svg.append(f'<path d="M84 {y}H1052" stroke="#ddd"/><text x="69" y="{y+6}" text-anchor="end">{i/5:.1f}</text>')
for i in range(0,91,15):
    svg.append(f'<text x="{84+968*i/90}" y="599" text-anchor="middle">{i}°</text>')
svg.append('<text x="84" y="32">MERL 100 · normalized response</text><text x="1052" y="32" text-anchor="end" fill="#c22">Schlick · (1 − cos θd)⁵</text><text x="568" y="630" text-anchor="middle">Difference angle θd</text><g clip-path="url(#area)">')
def line(values,color,style):
    pts=' '.join(f'{84+968*i/90:.2f},{570-515*v:.2f}' for i,v in enumerate(values))
    svg.append(f'<polyline points="{pts}" stroke="{color}" {style} fill="none"/>')
with (site/'fresnel.csv').open('w',newline='') as file:
    w=csv.writer(file)
    w.writerow(['material','theta_d','mean_rgb','normalized','schlick'])
    for i,name in enumerate(names):
        a=np.array(profiles[name])
        v=a-a[:45].mean()
        scale=2.5/v[45:85].sum()
        assert np.isfinite(scale) and scale>0 and len(v)==90
        line(v*scale,f'hsl({(i*137)%360},74%,34%)','stroke-width="1.3" opacity=".72"')
        w.writerows(zip([name]*90,angle,a,v*scale,f))
line(np.r_[f,1.],'#d00','stroke-width="5" stroke-dasharray="13 7"')
(site/'fresnel.svg').write_text(''.join(svg)+'</g></g></svg>',encoding='utf8')
(site/'materials.json').write_text(json.dumps(names,indent=2))
shutil.copyfile(root/'merl.csv',site/'rgb.csv')
html="""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Material atlas · MERL 100</title>
<style>body{background:#121719;color:#f0ede6;font:16px/1.55 system-ui;margin:auto;max-width:1160px;padding:4vw}h1,h2{font:normal clamp(30px,5vw,58px)/1.1 Georgia;margin:14px 0}h2{font-size:34px}small,a,summary{color:#efbf83}p{max-width:78ch;color:#c6ccce}section{margin:46px 0;border-top:1px solid #495053;padding-top:24px}img{width:100%;height:auto;display:block;margin:14px 0}button,select{background:#263237;color:white;border:1px solid #526064;padding:10px 16px;font:inherit;border-radius:3px;cursor:pointer}button[aria-pressed=true]{background:#efbf83;color:#131718}#pair{display:flex;gap:16px;max-width:480px}canvas{width:45%;height:auto;aspect-ratio:1;margin:14px 0}summary{cursor:pointer}</style>
<small>RUST RENDERER &nbsp; / &nbsp; MATERIAL STUDIES</small><h1>One hundred surfaces</h1>
<p>Each square shows a measured BRDF. Moving right increases the half angle. Moving up increases the difference angle. Switch to spheres to see the same materials under an outdoor sky.</p>
<button aria-pressed="true" id="slices">BRDF slices</button> <button aria-pressed="false" id="spheres">Lit spheres</button>
<a id="open" href="merl-slices.png">Full size</a><img id="atlas" src="merl-slices.webp" alt="MERL 100 in alphabetical order">
<label for="pick">Inspect a material </label><select id="pick"></select>
<div id="pair"><canvas width="160" height="160"></canvas><canvas width="160" height="160"></canvas></div>
<p>Choose a cell or use the menu. The left view is a raw reflectance slice at φd = 90°. The right view integrates the Kloppenheim sky with 1,024 samples per pixel. Both use fixed sRGB display with highlights clipped.</p>
<section><small>01 &nbsp; / &nbsp; MEASURED FABRIC</small><h2>Color at the silhouette</h2>
<img src="fabric-slices.webp" alt="Six fabric slices"><img src="fabric-spheres.webp" alt="Six fabric spheres">
<p>The bright top edge records grazing-angle response. On a lit sphere that response competes with the rest of the environment and can occupy only a few pixels at the rim.</p></section>
<section><small>02 &nbsp; / &nbsp; ANALYTIC DISNEY BRDF</small><h2>Roughness from 0 to 1</h2>
<img src="roughness-total.webp" alt="Six roughness steps"><p>Linear red 0.32, default dielectric specular. The upper-left highlight widens. The red lower-right region brightens as roughness increases.</p>
<details><summary>Separate diffuse and primary specular</summary><img src="roughness-diffuse.webp" alt="Diffuse"><img src="roughness-primary.webp" alt="Specular"></details>
<a href="disney.png"><img loading="lazy" src="disney.webp" alt="Disney parameter chart"></a><p>110 independent sphere renders · 512 samples per pixel · 4K outdoor lighting. The chart uses the existing renderer’s highlight shoulder.</p></section>
<section><small>03 &nbsp; / &nbsp; ANGULAR RESPONSE</small><h2>Fresnel comparison</h2><img src="fresnel.svg" alt="One hundred measured curves and Schlick reference">
<p>The dashed red line is Schlick’s angular weight. The colored lines show relative changes in the measured BRDF, so they can cross the reference. At 89° only light-red-paint is above it.</p>
<details><summary>How we reproduced Figure 10</summary><p>Average linear RGB over MERL half-angle bins 10–19 at φd = 90°. Subtract each material’s mean from 0° through 44°, then scale its 45°–84° samples to sum to 2.5. This matches the vector data in the published figure. Its caption gives 45°–80°. The chart displays 0–1 and the CSV retains signed values.</p></details>
<a href="fresnel.csv">Normalized curves</a> · <a href="rgb.csv">Raw angular means</a></section>
<footer><p>Measured data from Matusik, Pfister, Brand and McMillan, <a href="https://doi.org/10.5281/zenodo.8101681">MERL BRDF Database</a>, A Data-Driven Reflectance Model (2003). Interpolated, integrated and plotted here. MERL-derived images and data are shared under <a href="https://creativecommons.org/licenses/by-sa/4.0/">CC BY-SA 4.0</a>. HDRI from <a href="https://polyhaven.com/a/kloppenheim_06">Poly Haven</a>. Analytic studies follow <a href="https://media.disneyanimation.com/uploads/production/publication_asset/48/asset/s2012_pbs_disney_brdf_notes_v3.pdf">Burley’s Disney notes</a>.</p></footer>
<script>
const names=__NAMES__, q=id=>document.getElementById(id),pick=q('pick'),img=q('atlas'),modes=['slices','spheres'];
names.forEach(n=>pick.add(new Option(n,n)));
const sources=modes.map((m,k)=>{let a=new Image();a.onload=draw;a.src='merl-'+m+'.png';q(m).onclick=()=>{img.src='merl-'+m+'.webp';q('open').href=a.src;modes.forEach(v=>q(v).setAttribute('aria-pressed',String(v===m)))};return a});
function draw(){const i=pick.selectedIndex;document.querySelectorAll('canvas').forEach((c,k)=>{const a=sources[k];if(a.naturalWidth)c.getContext('2d').drawImage(a,20+180*(i%13),20+180*Math.floor(i/13),160,160,0,0,160,160)})}
pick.value='blue-fabric';pick.onchange=draw;
img.onclick=e=>{const b=img.getBoundingClientRect(),x=(e.clientX-b.left)*2360/b.width-20,y=(e.clientY-b.top)*1460/b.height-20,i=Math.floor(x/180)+13*Math.floor(y/180);if(x>=0&&y>=0&&x%180<160&&y%180<160&&i<100){pick.selectedIndex=i;draw()}};
</script></html>"""
(site/'index.html').write_text(html.replace('__NAMES__',json.dumps(names)),encoding='utf8')
shutil.make_archive(str(site.parent/'merl-web'),'zip',site)
