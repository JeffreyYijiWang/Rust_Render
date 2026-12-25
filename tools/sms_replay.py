"""Reproduce the gallery with the Rust example or check an existing replay directory."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from sms_publish import exe, out


def check(directory, rerender):
    records=json.loads((out/'site/sources.json').read_text(encoding='utf8'))
    jobs=set()
    results={}
    for name,record in records.items():
        settings=record['settings']
        scene,variant=settings['scene'],settings['variant']
        src=Path(record['source'])
        folder=directory/'panels' if src.parent.name=='panels' else directory
        if rerender and (scene,variant) not in jobs:
            cmd=[exe,scene,variant,'--out',folder]
            for key in ('width','spp','seed','grid','threads'):
                if key in settings:
                    cmd.extend(['--'+key,str(settings[key])])
            if 'mode' in settings:
                cmd.extend(['--cap',str(settings['mode']['cap'])])
            subprocess.run(cmd,check=True)
        jobs.add((scene,variant))
        raw=folder/src.name
        digest=hashlib.sha256(raw.read_bytes()).hexdigest()
        if digest!=record['sha256'] or (out/'site'/name).read_bytes()!=raw.read_bytes():
            raise ValueError(f'Rust replay mismatch for {name}')
        results[name]=digest
    print(f'{len(jobs)} Rust runs matched {len(results)} distinct original PNGs byte for byte.')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--compare',type=Path,help='Check files already rendered instead of rendering again')
    args=parser.parse_args()
    if args.compare:
        check(args.compare,False)
    else:
        with TemporaryDirectory(dir='target') as folder:
            check(Path(folder),True)
