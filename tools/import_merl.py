"""Prepare the 100 measured inputs from Zenodo. No code in the ZIP is executed."""
from pathlib import Path
import hashlib,shutil,urllib.request,zipfile,sys

archive=Path(sys.argv[1]) if len(sys.argv)>1 else Path('target/merl-parts/database.zip')
archive.parent.mkdir(parents=True,exist_ok=True)
if not archive.exists():
    url='https://zenodo.org/api/records/8101681/files/BRDFDatabase.zip/content'
    with urllib.request.urlopen(url) as src, archive.open('xb') as dst:
        shutil.copyfileobj(src,dst)
with archive.open('rb') as src:
    if hashlib.file_digest(src,'md5').hexdigest()!='7141af4c12b4c4feed299769260b3604':
        raise ValueError('Expected the original Zenodo 8101681 archive')
folder=Path('target/merl')
folder.mkdir(exist_ok=True)
with zipfile.ZipFile(archive) as z:
    files=[f for f in z.infolist() if f.filename.endswith('.binary') and f.file_size==34992012]
    if len({Path(f.filename).name for f in files})!=100:
        raise ValueError('Unexpected database layout')
    for f in files:
        p=folder/Path(f.filename).name
        if not p.exists():
            p.write_bytes(z.read(f))
        elif p.read_bytes()!=z.read(f):
            raise ValueError(f'Refusing to overwrite {p}')
print('Verified MERL 100')
