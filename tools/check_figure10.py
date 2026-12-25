"""Independent v3 PDF comparison. Requires NumPy and PyMuPDF. No PDF data used in rendering."""
import csv
import hashlib
from pathlib import Path
import sys

import numpy as np
import pymupdf

pdf = Path(sys.argv[1]) if len(sys.argv)>1 else Path("target/disney.pdf")
if hashlib.sha256(pdf.read_bytes()).hexdigest() != "4c703059f6563d57b7b3ed7be055973b434b917c47d5de816bba63fc271e38a3":
    raise ValueError("Expected Burley's 27-page Disney v3 PDF")

with pymupdf.open(pdf) as doc:
    lines = doc[7].get_drawings()
# The red dashed curve spans the full unit square in chart coordinates.
ref, = [a for a in lines if len(a['items']) == 90 and a['dashes'].startswith('[ 6 6 ]')]
box = ref['rect']

def points(line):
    segments = line['items']
    pts = [segments[0][1]]+[s[2] for s in segments]
    x,y = np.array(pts).T
    np.testing.assert_allclose((x-box.x0)*90/box.width,np.arange(len(x)),atol=0.0001)
    return (box.y1-y)/box.height

paper = np.array([points(a) for a in lines if len(a['items'])==89 and abs(a['rect'].x0-box.x0)<0.01])
assert paper.shape==(100,90)
directory=Path("benchmarks/disney/merl")
with (directory/'fresnel.csv').open() as file:
    rows=list(csv.DictReader(file))
assert len(rows)==9000
names=[r['material'] for r in rows[::90]]
assert len(set(names))==100
measured=np.array([float(r['normalized']) for r in rows]).reshape(100,90)
schlick=np.array([float(r['schlick']) for r in rows]).reshape(100,90)
# PDF path order differs from filename order. Require one distinct path per material.
error=np.max(np.abs(measured[:,None,:]-paper[None,:,:]),axis=2)
assert len(set(error.argmin(axis=1)))==100
worst=error.min(axis=1).max()
reference_error=np.abs(schlick-points(ref)[:90]).max()
assert worst<1e-6 and reference_error<1e-6
print(f'100 distinct curves, maximum absolute error {worst:.3g}, reference {reference_error:.3g}')
for i in [75,80,85,89]:
    print(i,'degrees above reference:',np.array(names)[measured[:,i]>schlick[:,i]])
