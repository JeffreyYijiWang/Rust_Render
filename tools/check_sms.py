"""Validate linear results, website references, solver metadata and channel sums."""
import os, json, re, zipfile, hashlib
from pathlib import Path
os.environ['OPENCV_IO_ENABLE_OPENEXR']='1'
import cv2
import numpy as np
from PIL import Image

root=Path('benchmarks/sms_figures')
site=root/'site'
sources=json.loads((site/'sources.json').read_text(encoding='utf8'))
images=set()
for name,record in sources.items():
    source=root/record['source']
    assert source.read_bytes()==(site/name).read_bytes(),name
    assert hashlib.sha256(source.read_bytes()).hexdigest()==record['sha256']
    images.add(name)
    for variant in record['webp']:
        assert variant not in images
        images.add(variant)
        assert (site/variant).exists()
assert images=={p.name for p in site.iterdir() if p.suffix in ('.webp','.png')}
print('Verified',len(sources),'originals and',len(images)-len(sources),'display derivatives')
for src in re.findall(r'(?:src|href)="([^"]+)"',(site/'index.html').read_text(encoding='utf8')):
    if not src.startswith('https://'):
        assert (site/src).is_file(),src
for name,size in json.loads((site/'sizes.json').read_text()).items():
    assert list(Image.open(site/(name+'.webp')).size)==size
    assert Image.open(site/(name+'-sm.webp')).width==480
with zipfile.ZipFile(root/'sms-web.zip') as z:
    assert z.testzip() is None
    assert set(z.namelist())=={p.name for p in site.iterdir()}

def linear(path):
    x=cv2.imread(str(path),-1)
    assert x is not None and x.shape[-1]==3 and np.isfinite(x).all() and x.min()>=0,path
    return x.astype(np.float64)

settings={}
for folder,expected in [('fixed',45),('timed',45),('panels',13),('final',9)]:
    records=list((root/folder).glob('*.json'))
    assert len(records)==expected,(folder,len(records))
    for p in records:
        d=json.loads(p.read_text())
        x=linear(p.with_suffix('.exr'))
        assert x.shape==(d['height'],d['width'],3)
        assert Image.open(p.with_suffix('.png')).size==(d['width'],d['height'])
        if 'layer_means' in d:
            layers=[linear(p.with_name(p.stem+'-'+s+'.exr')) for s in ('ordinary','glints','single','multi')]
            assert np.allclose(sum(layers),x,rtol=1e-6,atol=1e-8)
            if d['scene']=='13_scene':
                assert min(a.mean() for a in layers)>0
        else:
            assert np.allclose(x.mean(axis=(0,1))[::-1],d['mean'],rtol=1e-6)
            assert d['fallback_to_half']==0
            assert d['mode']['half']==('half' in d['variant'] or d['variant'].startswith('mnee'))
            assert d['mode']['two']==('two' in d['variant'])
        settings[folder+'/'+p.stem]=d
assert len(json.loads((root/'measurements.json').read_text()))==30
for r in json.loads((root/'solutions.json').read_text()):
    assert r['roots'] and all(v['residual']<1e-5 for v in r['roots'])
    if r['name'].startswith('solutions'):
        assert np.loadtxt(root/(r['name']+'.csv'),delimiter=',').shape==(300,300)
(root/'runs.json').write_text(json.dumps(settings,indent=2))
a,b,c=[linear(root/'final'/f'8_sphere-{v}-42.exr') for v in ['angle','half','web']]
print('Validated',len(settings),'runs and all website assets')
for name,x in [('angle',a),('half',b)]:
    print(name,'mean',x.mean(),'peak',x.max(),'MAE',np.abs(x-c).mean(),
          'RMSE to filtered forward image',np.sqrt(np.mean((x-c)**2)),
          'display-range RMSE',np.sqrt(np.mean((x.clip(0,1)-c.clip(0,1))**2)))
