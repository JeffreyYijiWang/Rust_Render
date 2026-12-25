"""Create a compact SVG from BRDF timings and display-space errors."""
import csv
from pathlib import Path
root=Path("benchmarks/results")
with (root/"brdf-error.csv").open() as f:
    rows=list(csv.DictReader(f))
models=dict.fromkeys(row["model"] for row in rows)
colors=["#38bdf8","#fb923c","#818cf8","#2dd4bf","#e879f9","#facc15"]
svg=['<svg xmlns="http://www.w3.org/2000/svg" width="940" height="436" viewBox="0 0 940 436"><rect width="940" height="436" fill="#111827" rx="12"/>']
def text(x,y,label,size=14,c="#cbd5e1"):
    svg.append(f'<text x="{x}" y="{y}" fill="{c}" font-family="Segoe UI, sans-serif" font-size="{size}">{label}</text>')
text(24,38,"Material convergence",24,"white")
text(24,63,"48 px wide   /   96 spp independent reference   /   display RGB RMSE")
text(625,105,"Model",15)
text(823,105,"32 spp",15)
for i in range(5):
    y=365-i*64
    svg.append(f'<path d="M76 {y}H570" stroke="#374151"/>')
    text(24,y+5,f"{i/10:.1f}")
for i,v in enumerate([1,4,16,32]):
    text(76+i*160,390,str(v))
text(220,419,"Samples per pixel")
for i,(m,c) in enumerate(zip(models,colors)):
    points=[]
    for row in rows:
        if row["model"]==m and row["trial"]!="timed":
            error=float(row["rmse"])
            x,y=76+160*len(points),365-640*error
            points.append(f"{x},{y:.2f}")
            svg.append(f'<circle cx="{x}" cy="{y}" r="4" fill="{c}"/>')
    svg.append(f'<polyline points="{" ".join(points)}" fill="none" stroke="{c}" stroke-width="2"/>')
    text(625,140+i*37,m.replace("_"," ").title(),16,c)
    text(823,140+i*37,f"{error:.4f}",16,c)
svg.append("</svg>")
Path("benchmarks/reports/brdf.svg").write_text("".join(svg),encoding="utf-8")
