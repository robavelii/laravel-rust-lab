// S7 steady state: a constant 50 RPS for 5 minutes on the S2 programme endpoint.
// The point is CPU and RSS headroom (scripts/run.sh samples them), not throughput.
// RATE and DURATION are overridable only so the script can be smoke-tested quickly.
// Like Laravel's steady table, report the best full 10 s window:
//   python3 bench/scripts/best-window.py --mode steady <samples.json.gz>
import { commonOptions, constant, getProgram, num, programPages, str } from './lib.js';

export const options = Object.assign({}, commonOptions, {
  scenarios: { steady: constant(num('RATE', 50), str('DURATION', '5m'), 'steady') },
});

export function setup() {
  return { pages: programPages() };
}

export function steady(fixture) {
  getProgram(fixture.pages);
}
