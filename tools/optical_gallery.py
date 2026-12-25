"""Export matched PNG pairs from the same path-traced EXR, plus an offline wipe."""
from pathlib import Path
import json
import shutil
import zipfile
from PIL import Image
from study_gallery import process

def publish(root):
    site=root/"site"
    html="""<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Optical studies · Rust renderer</title>
<style>
body{font:16px/1.55 system-ui;background:#121516;color:#f6f3ea;margin:4% auto;width:92%;max-width:1440px}
small,a{color:#e9bf85} h1,h2{font:normal clamp(32px,5vw,68px)/1.1 Georgia;margin:.35em 0}h2{font-size:36px}
article{border-top:1px solid #525254;margin:36px 0;padding:20px 0}
p{max-width:70ch;color:#c3caca}nav{display:flex;justify-content:space-between;margin:14px 0}
figure{margin:0;position:relative;overflow:hidden;--split:50%}img{width:100%;display:block;height:auto}
.before,input{position:absolute;inset:0}.before{clip-path:inset(0 calc(100% - var(--split)) 0 0)}
input{width:100%;height:100%;margin:0;opacity:0;cursor:ew-resize;touch-action:pan-y}
figure:focus-within{outline:2px solid #e9bf85}
i{position:absolute;left:var(--split);top:0;bottom:0;background:white;width:2px;box-shadow:0 0 5px black}
i:after{content:'↔';position:absolute;top:50%;transform:translate(-50%,-50%);background:#14161be0;text-align:center;width:38px;font:24px/38px system-ui;border:2px solid;border-radius:50%}
</style><small>RUST RENDERER &nbsp; / &nbsp; GPU PATH TRACING</small>
<h1>Optical studies</h1><p>Drag the divider or use the arrow keys to compare the same samples before and after Open Image Denoise. Both versions share the same filmic display curve.</p>"""
    for name,title,description in [
        ("glasslab","Glass Lab","Three rectangular lights illuminate coloured glass, polished brass and an ivory stage."),
        ("bicycle","Bicycle","Static PLT camera and directional sun. The missing environment uses Kloppenheim 06. Coatings, diffraction and polarisation are approximated with RGB shading.")]:
        m=json.loads((root/(name+".json")).read_text())
        scene=json.loads((Path("scenes/studies")/(name+".json")).read_text())
        process(name,root,site,scene["display_exposure"],save_raw=True,filmic=True)
        (site/f"{name}-reference.png").replace(site/f"{name}-raw.png")
        (site/f"{name}.png").replace(site/f"{name}-denoised.png")
        for suffix in ("raw","denoised"):
            with Image.open(site/f"{name}-{suffix}.png") as im:
                im.load()
                assert im.size==(m["width"],m["height"])
        assert (site/f"{name}-raw.png").read_bytes()!=(site/f"{name}-denoised.png").read_bytes()
        html+=f"""<article><small>{m['width']} × {m['height']} · {m['samples']:,} spp · depth {m['max_depth']} · {m['triangles']:,} triangles</small>
<h2>{title}</h2><p>{description}</p>
<nav><a href="{name}-raw.png">Original PNG</a><a href="{name}-denoised.png">Denoised PNG</a></nav>
<figure><img src="{name}-denoised.png" alt="Denoised {title}">
<img class="before" src="{name}-raw.png" alt="Unfiltered {title}">
<i></i><input type="range" aria-label="{title} original percentage" value="50" oninput="this.parentElement.style.setProperty('--split', this.value+'%')"></figure></article>"""
    (site/"index.html").write_text(html+"</html>",encoding="utf8")
    archive=shutil.make_archive(str(root/"optical-gallery"),"zip",site)
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None
        for p in site.iterdir():
            assert z.read(p.name)==p.read_bytes()

if __name__=="__main__":
    publish(Path("benchmarks/optical"))
