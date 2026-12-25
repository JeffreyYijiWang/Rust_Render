"""Summarize grouped independent frame measurements without display transforms."""
import json, csv
from pathlib import Path
from collections import defaultdict
import numpy as np
root=Path(__file__).parent
groups=defaultdict(list)
for line in ((root/"runs.jsonl").read_text()+((root/"extra.jsonl").read_text() if (root/"extra.jsonl").exists() else "")).splitlines():
    r=json.loads(line)
    groups[r["case"]].append(r)

with (root/"summary.csv").open("w",newline="") as f:
    w=csv.writer(f)
    w.writerow("case spp threads seconds setup mean se_mean linear_rmse roi_mean roi_rmse success_rate residual_evals visible roots mean_repeats p50 p95 p99 max".split())
    for name,records in groups.items():
        stats=[r["stats"]["sms"] for r in records]
        def avg(k):return float(np.mean([r[k] for r in records]))
        def count(k):return sum(s[k] for s in stats)
        hist=np.sum([s["histogram"] for s in stats],axis=0)
        def q(p):
            if hist.sum()==0:return ""
            i=np.searchsorted(np.cumsum(hist),p*hist.sum())
            return i if i<16 else ">=16"
        w.writerow([name,records[0]["spp"],records[0]["threads"],avg("seconds"),avg("prep"),avg("mean"),
            np.std([r["mean"] for r in records],ddof=1)/len(records)**.5,avg("rmse"),avg("roi"),avg("roi_rmse"),
            count("success")/max(1,count("trials")),count("evaluations"),count("visible"),count("roots"),
            count("repeats")/max(1,hist.sum()),q(.5),q(.95),q(.99),max(s["max_repeats"] for s in stats)])
