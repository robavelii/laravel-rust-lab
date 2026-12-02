# Benchmarks

Scenarios S0–S8 are defined in [../PLAN.md](../PLAN.md#scenarios). k6 scripts go in `k6/`.
Raw results go in `results/`, which is git-ignored except for the summaries copied into `REPORT.md`.

Run a script with the pinned k6 image:

    make k6 SCRIPT=bench/k6/<script>.js
