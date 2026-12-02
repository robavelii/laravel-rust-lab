#!/usr/bin/env python3
"""Samples a container's CPU and memory once per interval and writes CSV to stdout.

Reads the same cgroup v2 counters `docker stats` reports (cpu.stat usage_usec and
memory.current), which is cheap enough to run every second next to a load test.
Falls back to `docker stats --no-stream` when the cgroup isn't reachable.

CPU is a percentage of one core (100 = one full core), like `docker stats`.
Memory is `memory.current` minus inactive file cache, which is what `docker stats`
shows as MEM USAGE.

  sample-stats.py CONTAINER [--interval 1] > stats.csv     (stop with SIGTERM/SIGINT)
"""

import argparse
import os
import signal
import subprocess
import sys
import time


def cgroup_dir(container):
    cid = subprocess.run(["docker", "inspect", "-f", "{{.Id}}", container],
                         check=True, capture_output=True, text=True).stdout.strip()
    for path in (f"/sys/fs/cgroup/system.slice/docker-{cid}.scope",
                 f"/sys/fs/cgroup/docker/{cid}"):
        if os.path.isdir(path):
            return path
    return None


def read_kv(path):
    values = {}
    with open(path) as handle:
        for line in handle:
            key, _, value = line.partition(" ")
            values[key] = int(value)
    return values


def mem_usage(directory):
    with open(os.path.join(directory, "memory.current")) as handle:
        current = int(handle.read())
    stat = read_kv(os.path.join(directory, "memory.stat"))
    return current - stat.get("inactive_file", 0)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("container")
    parser.add_argument("--interval", type=float, default=1.0)
    args = parser.parse_args()

    running = True

    def stop(*_):
        nonlocal running
        running = False

    signal.signal(signal.SIGTERM, stop)
    signal.signal(signal.SIGINT, stop)

    out = sys.stdout
    out.write("unix_time,cpu_percent,mem_bytes\n")
    out.flush()
    directory = cgroup_dir(args.container)

    if directory is None:
        # Slower fallback: each call takes about a second by itself.
        while running:
            result = subprocess.run(
                ["docker", "stats", "--no-stream", "--format", "{{.CPUPerc}},{{.MemUsage}}", args.container],
                capture_output=True, text=True)
            if result.returncode == 0:
                cpu, mem = result.stdout.strip().split(",", 1)
                out.write(f"{time.time():.3f},{cpu.rstrip('%')},{mem.split('/')[0].strip()}\n")
                out.flush()
        return 0

    stat_path = os.path.join(directory, "cpu.stat")
    prev_usage = read_kv(stat_path)["usage_usec"]
    prev_time = time.monotonic()
    next_tick = prev_time + args.interval
    while running:
        delay = next_tick - time.monotonic()
        if delay > 0:
            time.sleep(delay)
        next_tick += args.interval
        try:
            usage = read_kv(stat_path)["usage_usec"]
            mem = mem_usage(directory)
        except FileNotFoundError:
            break  # container stopped
        now = time.monotonic()
        cpu = (usage - prev_usage) / ((now - prev_time) * 1e6) * 100
        prev_usage, prev_time = usage, now
        out.write(f"{time.time():.3f},{cpu:.2f},{mem}\n")
        out.flush()
    return 0


if __name__ == "__main__":
    sys.exit(main())
