"""Run from the repository root with a release Render binary built with gpu,vulkan."""
import csv
import json
import statistics
import subprocess
import sys
from pathlib import Path

import matplotlib.pyplot as plt

out = Path("docs/showcase")
out.mkdir(exist_ok=True)
csv_path = out / "speed.csv"
cases = {
    "Sequential": ["sequential"],
    "Rayon": ["rayon"],
    "Crossbeam": ["crossbeam"],
    "Hybrid CPU": ["hybrid"],
    "wgpu": ["gpu"],
    "Vulkan query": ["vulkan-rt", "--rt-mode", "query"],
    "Vulkan pipeline": ["vulkan-rt", "--rt-mode", "pipeline"],
}


def collect(exe):
    with csv_path.open("w", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(["backend", "round", "execution_s", "encoding_s", "build_s",
                         "primary", "dispatch_s", "first_pass_s"])
        for trial in range(4):
            order = list(cases)
            if trial % 2:
                order.reverse()
            for name in order:
                cmd = [exe, "scenes/transport.json", "--width", "384", "--height", "256",
                       "--samples", "32", "--depth", "12", "--seed", "42", "--stats",
                       "--output", "target/diagnostic.png", "--backend", *cases[name]]
                run = subprocess.run(cmd, text=True, capture_output=True)
                if run.returncode:
                    raise RuntimeError(run.stdout + run.stderr)
                s = next(json.loads(line) for line in run.stdout.splitlines() if line.startswith("{"))
                assert s["primary"] == 384*256*32
                print(trial, name, round(s["execution_s"], 4), flush=True)
                if trial:
                    writer.writerow([name, trial, s["execution_s"], s["encoding_s"],
                                     s["world_build_s"], int(s["primary"]),
                                     (s["device"] or {}).get("synchronized_s"), s["preview_s"]])
                    stream.flush()


def graph():
    with csv_path.open() as f:
        data = list(csv.DictReader(f))
    groups = [[float(d["execution_s"]) for d in data if d["backend"] == k] for k in cases]
    assert all(len(g) == 3 for g in groups)
    med = list(map(statistics.median, groups))
    colors = ["#64748b"] + ["#097f77"]*3 + ["#455ac0"]*3
    fig, axes = plt.subplots(1, 2, figsize=(12, 4.6), sharey=True)
    for ax, values, title in zip(axes, [med, [med[0]/v for v in med]],
                                 ["Render time (seconds)", "Speedup over sequential"]):
        ax.barh(list(cases), values, height=.58, color=colors)
        ax.set_xlim(0, max(values)*1.3)
        ax.set_title(title, loc="left", pad=15, weight="bold")
        ax.spines[:].set_visible(False)
        ax.tick_params(length=0, pad=8)
        ax.set_axisbelow(True)
        ax.grid(axis="x", color="#e4e9ef")
        for i, val in enumerate(values):
            label = f"{val:.3f}" if ax is axes[0] else f"{val:.2f}x"
            ax.text(val + max(values)*.025, i, label, va="center", fontsize=10)
    axes[0].invert_yaxis()
    fig.tight_layout()
    fig.savefig(out / "speed.png", dpi=150)
    print(list(zip(cases, med, [round(med[0]/v,2) for v in med])))


if __name__ == "__main__":
    if sys.argv[1] != "--plot":
        collect(sys.argv[1])
    graph()
