"""Composite disjoint path classes in linear HDR and publish side-by-side comparisons."""
from pathlib import Path
import json
import shutil
import subprocess
import zipfile
from study_gallery import cv2, np, display_image, oidn

root = Path("benchmarks/glasslab-sms")
site = root / "site"
reference = Path("benchmarks/optical")

def load(path):
    a = cv2.imread(str(path), -1)
    assert a is not None and np.isfinite(a).all() and np.min(a) >= 0
    return a

def publish():
    site.mkdir(exist_ok=True)
    scene = json.loads(Path("scenes/studies/glasslab.json").read_text())
    pt = json.loads((reference/"glasslab.json").read_text())
    base = json.loads((root/"glasslab-base.json").read_text())
    sms = json.loads((root/"glasslab-sms.json").read_text())
    for key in ("width","height","seed","samples","max_depth","triangles"):
        assert pt[key]==base[key], key
    for key in ("width","height","seed"):
        assert pt[key]==sms[key], key
    assert sms["stats"]["visible"]>0
    exposure = scene["display_exposure"]
    for label in ("raw","denoised"):
        shutil.copyfile(reference/"site"/f"glasslab-{label}.png",site/f"pt-{label}.png")
    original = load(reference/"glasslab.exr")
    common = load(root/"glasslab-base.exr")
    matched = load(root/"glasslab-sms-matched-layer.exr")
    full = load(root/"glasslab-sms-layer.exr")
    assert original.shape==common.shape==full.shape==matched.shape
    assert (matched<=full+1e-5).all()
    # Compare original and reconstructed path classes before any display transform.
    delta=original-common
    report={"removed_pt_sum":float(delta.sum(dtype=np.float64)),
            "matched_sms_sum":float(matched.sum(dtype=np.float64)),
            "unlimited_sms_sum":float(full.sum(dtype=np.float64)),
            "negative_delta_pixels":int((delta.min(axis=2)<-1e-5).sum())}
    print(report)
    (root/"diagnostics.json").write_text(json.dumps(report,indent=2))
    for key,layer in [("matched",matched),("full",full)]:
        image=common+layer
        assert cv2.imwrite(str(root/f"glasslab-{key}.exr"),image)
        display_image(image,exposure,True).save(site/f"{key}-raw.png")
        display_image(layer,exposure,True).save(site/f"{key}-layer.png")
        temp=Path("target/optical")/f"sms-{key}.pfm"
        clean=temp.with_name(f"clean-{key}.pfm")
        assert cv2.imwrite(str(temp),image)
        subprocess.run([oidn,"--hdr",temp,"-o",clean,"-q","high"],check=True)
        display_image(cv2.imread(str(clean),-1),exposure,True).save(site/f"{key}-denoised.png")
    template=Path("tools/glasslab_sms.html").read_text(encoding="utf8")
    html=template.replace("@SPP@",str(pt["samples"])).replace("@PERPAIR@",str(sms["samples_per_pair"])).replace("@LIMIT@",str(scene["indirect_emitter_limit"]))
    (site/"index.html").write_text(html,encoding="utf8")
    archive=shutil.make_archive(str(root/"glasslab-sms"),"zip",site)
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None
        for file in site.iterdir():
            assert z.read(file.name)==file.read_bytes()

if __name__=="__main__":
    publish()
