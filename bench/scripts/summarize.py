#!/usr/bin/env python3
"""Collects one day's campaign results into a JSON summary (stdout).

  summarize.py bench/results/<date>
"""
import csv, glob, json, os, statistics, subprocess, sys

d = sys.argv[1]
here = os.path.dirname(os.path.abspath(__file__))


def stats_csv(path):
    if not os.path.exists(path):
        return None
    rows = list(csv.DictReader(open(path)))
    cpu = [float(r[k]) for r in rows for k in r if k.startswith("cpu") and r[k]]
    mem = [float(r[k]) for r in rows for k in r if k.startswith("mem") and r[k]]
    if not cpu:
        return None
    return {"cpu_avg": statistics.mean(cpu), "cpu_max": max(cpu), "mem_avg_mb": statistics.mean(mem) / 2**20 if mem and max(mem) > 1e5 else (statistics.mean(mem) if mem else None),
            "mem_max_mb": max(mem) / 2**20 if mem and max(mem) > 1e5 else (max(mem) if mem else None)}


def best(path, mode="ramp"):
    out = subprocess.run([sys.executable, f"{here}/best-window.py", "--json", "--mode", mode, path], capture_output=True, text=True)
    try:
        return json.loads(out.stdout)
    except json.JSONDecodeError:
        return {"error": out.stderr.strip() or out.stdout.strip()}


res = {}
for target in ["podium", "php", "axum"]:
    t = res[target] = {}
    for s in ["s1", "s2"]:
        runs = []
        for f in sorted(glob.glob(f"{d}/{target}-{s}-run*.oha.json")):
            j = json.load(open(f))
            p = j["latencyPercentiles"]
            runs.append({"rps": j["summary"]["requestsPerSec"], "success": j["summary"]["successRate"],
                         "p50_ms": p["p50"] * 1000, "p99_ms": p["p99"] * 1000,
                         "stats": stats_csv(f.replace(".oha.json", ".stats.csv"))})
        if runs:
            t[s] = {"runs": runs, "median_rps": statistics.median(r["rps"] for r in runs)}
    runs = []
    for f in sorted(glob.glob(f"{d}/{target}-s3-run*.json")):
        m = json.load(open(f))["metrics"]
        h, fl = m["http_req_duration"], m["http_req_failed"]
        runs.append({"reqs": m["http_reqs"]["count"], "p50_ms": h["med"], "p95_ms": h["p(95)"], "p99_ms": h.get("p(99)"),
                     "failed": fl.get("value", fl.get("rate")), "checks_failed": m.get("checks", {}).get("fails"),
                     "stats": stats_csv(f.replace(".json", ".stats.csv"))})
    if runs:
        t["s3"] = {"runs": runs, "median_p95_ms": statistics.median(r["p95_ms"] for r in runs)}
    if os.path.exists(f"{d}/{target}-s7.json"):
        m = json.load(open(f"{d}/{target}-s7.json"))["metrics"]
        h = m["http_req_duration"]
        t["s7"] = {"p50_ms": h["med"], "p95_ms": h["p(95)"], "p99_ms": h.get("p(99)"),
                   "failed": m["http_req_failed"].get("value", m["http_req_failed"].get("rate")),
                   "stats": stats_csv(f"{d}/{target}-s7.stats.csv")}
    rp = f"{d}/{target}-ramp-program.samples.json.gz"
    if os.path.exists(rp):
        t["ramp"] = {"best": best(rp), "stats": stats_csv(f"{d}/{target}-ramp-program.stats.csv")}
for target in ["s0-rust", "s0-php"]:
    rp = f"{d}/{target}-ramp.samples.json.gz"
    if os.path.exists(rp):
        res[target] = {"ramp": {"best": best(rp), "stats": stats_csv(f"{d}/{target}-ramp.stats.csv")}}
json.dump(res, sys.stdout, indent=1, default=str)
