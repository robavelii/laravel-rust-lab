#!/usr/bin/env python3
"""Best 10-second window from k6 JSON output (`k6 run --out json=...`), Laravel's method.

Follows the "Read the results" section of laravel/laravel-framework-benchmarking-2026:

  ramp   (default) Bucket points into non-overlapping 10 s windows from the run's
         start. An `http_req_failed` point of 0 is a success, 1 a failure. Among
         full windows with zero failures, take the one with the most successes;
         RPS = successes / 10. Report that window's dropped iterations and failed
         checks alongside it.
  steady Take the full window with the most successes (ties: the earliest),
         failures allowed. Report p50/p95/p99 of that window's
         `http_req_duration` (failures included) and failures over the whole run.

Percentiles interpolate at zero-based position (n - 1) * p / 100.
Only points tagged phase=load count, except dropped_iterations (all points).
Points without a phase tag count as load (for scripts that don't tag phases).

Usage:
  best-window.py [--mode ramp|steady] [--window 10] [--start ISO8601] [--json] FILE[.gz]
"""

import argparse
import gzip
import json
import math
import sys
from collections import defaultdict
from datetime import datetime, timezone


def parse_time(value):
    # k6 writes RFC 3339 with up to nanosecond precision and a zone suffix.
    if value.endswith("Z"):
        value = value[:-1] + "+00:00"
    main, _, rest = value.partition(".")
    if rest:
        digits = ""
        i = 0
        while i < len(rest) and rest[i].isdigit():
            digits += rest[i]
            i += 1
        zone = rest[i:]
        frac = float("0." + digits) if digits else 0.0
        base = datetime.fromisoformat(main + zone)
    else:
        frac = 0.0
        base = datetime.fromisoformat(main)
    if base.tzinfo is None:
        base = base.replace(tzinfo=timezone.utc)
    return base.timestamp() + frac


def percentile(values, p):
    if not values:
        return None
    ordered = sorted(values)
    pos = (len(ordered) - 1) * p / 100
    lo = math.floor(pos)
    hi = math.ceil(pos)
    return ordered[lo] + (ordered[hi] - ordered[lo]) * (pos - lo)


def is_load(tags):
    phase = (tags or {}).get("phase")
    return phase is None or phase == "load"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("file")
    parser.add_argument("--mode", choices=["ramp", "steady"], default="ramp")
    parser.add_argument("--window", type=float, default=10.0, help="window length in seconds")
    parser.add_argument("--start", help="run start (ISO 8601); default: first sample")
    parser.add_argument("--json", action="store_true", help="print JSON instead of text")
    args = parser.parse_args()

    opener = gzip.open if args.file.endswith(".gz") else open
    points = []  # (t, metric, value, tags)
    first = None
    last = None
    with opener(args.file, "rt") as handle:
        for line in handle:
            line = line.strip()
            if not line:
                continue
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            if row.get("type") != "Point":
                continue
            metric = row.get("metric")
            if metric not in ("http_req_failed", "http_req_duration", "checks", "dropped_iterations"):
                continue
            data = row["data"]
            t = parse_time(data["time"])
            points.append((t, metric, data["value"], data.get("tags") or {}))
            first = t if first is None or t < first else first
            last = t if last is None or t > last else last

    if not points:
        print("no k6 points found", file=sys.stderr)
        return 1

    start = parse_time(args.start) if args.start else first
    width = args.window
    full_windows = int((last - start) // width)  # windows that end before the last sample

    windows = defaultdict(lambda: {"ok": 0, "failed": 0, "durations": [], "dropped": 0, "checks_failed": 0})
    run_failed = 0
    run_ok = 0
    run_dropped = 0
    for t, metric, value, tags in points:
        index = int((t - start) // width)
        if metric == "dropped_iterations":
            run_dropped += value
            if 0 <= index < full_windows:
                windows[index]["dropped"] += value
            continue
        if not is_load(tags):
            continue
        if metric == "http_req_failed":
            if value:
                run_failed += 1
            else:
                run_ok += 1
        if not 0 <= index < full_windows:
            continue
        w = windows[index]
        if metric == "http_req_failed":
            if value:
                w["failed"] += 1
            else:
                w["ok"] += 1
        elif metric == "http_req_duration":
            w["durations"].append(value)
        elif metric == "checks" and not value:
            w["checks_failed"] += 1

    candidates = []
    for index in range(full_windows):
        w = windows[index]
        if args.mode == "ramp" and w["failed"] > 0:
            continue
        candidates.append((w["ok"], -index, index))

    result = {
        "mode": args.mode,
        "window_seconds": width,
        "full_windows": full_windows,
        "run": {"ok": run_ok, "failed": run_failed, "dropped_iterations": run_dropped},
        "best": None,
    }
    if candidates:
        _, _, index = max(candidates)
        w = windows[index]
        result["best"] = {
            "window_index": index,
            "window_start_offset_s": index * width,
            "rps": w["ok"] / width,
            "ok": w["ok"],
            "failed": w["failed"],
            "dropped_iterations": w["dropped"],
            "failed_checks": w["checks_failed"],
            "p50_ms": percentile(w["durations"], 50),
            "p95_ms": percentile(w["durations"], 95),
            "p99_ms": percentile(w["durations"], 99),
        }

    if args.json:
        print(json.dumps(result, indent=2))
        return 0

    print(f"{full_windows} full {width:g}s windows; run: {run_ok} ok, {run_failed} failed, "
          f"{run_dropped:g} dropped iterations")
    best = result["best"]
    if best is None:
        print("no qualifying window" + (" (every full window had a failure)" if args.mode == "ramp" else ""))
        return 2
    fmt = lambda v: "n/a" if v is None else f"{v:.2f}"
    print(f"best window #{best['window_index']} (+{best['window_start_offset_s']:g}s): "
          f"{best['rps']:.1f} RPS ({best['ok']} ok, {best['failed']} failed, "
          f"{best['dropped_iterations']:g} dropped, {best['failed_checks']} failed checks)")
    print(f"latency in window: p50 {fmt(best['p50_ms'])} ms, p95 {fmt(best['p95_ms'])} ms, "
          f"p99 {fmt(best['p99_ms'])} ms")
    return 0


if __name__ == "__main__":
    sys.exit(main())
