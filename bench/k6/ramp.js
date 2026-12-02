// Peak-throughput ramp, Laravel's method: ramping-arrival-rate from START_RATE (1) to
// RATE (2000) RPS over DURATION (20m), 200 preallocated / 1,500 max VUs, 5 s timeouts,
// no abort thresholds. Report the best full 10-second window with zero failed requests:
//   python3 bench/scripts/best-window.py bench/results/<date>/<target>-ramp.samples.json.gz
//
// ENDPOINT picks the traffic: program (default, S2), ping (S1) or mixed (S3, needs TOKEN).
//   k6 run -e BASE_URL=... -e SLUG=... -e ENDPOINT=program -e RATE=2000 -e DURATION=20m ramp.js
import http from 'k6/http';
import { check } from 'k6';
import {
  BASE_URL, TIMEOUT, commonOptions, getMe, jsonHeaders, getProgram, invalidTalk, num, postTalk, programPages, str, validTalk,
} from './lib.js';

const endpoint = str('ENDPOINT', 'program');
const startRate = num('START_RATE', 1);
const endRate = num('RATE', 2000);
const duration = str('DURATION', '20m');

// `share` is a percentage of the total rate, expressed per 100 s (Laravel's trick for
// keeping fractional rates exact).
function ramp(exec, share) {
  return {
    executor: 'ramping-arrival-rate',
    exec,
    timeUnit: '100s',
    startRate: startRate * share,
    stages: [{ duration, target: endRate * share }],
    preAllocatedVUs: Math.max(1, Math.ceil((200 * share) / 100)),
    maxVUs: Math.max(2, Math.ceil((1500 * share) / 100)),
    gracefulStop: TIMEOUT,
    tags: { phase: 'load', operation: exec },
  };
}

const mixes = {
  ping: { ping: ramp('ping', 100) },
  program: { program: ramp('program', 100) },
  mixed: {
    read_program: ramp('program', 35),
    read_me: ramp('readMe', 35),
    create_valid: ramp('createValid', 20),
    create_invalid: ramp('createInvalid', 10),
  },
};
if (!mixes[endpoint]) throw new Error('ENDPOINT must be ping, program or mixed');

export const options = Object.assign({}, commonOptions, { scenarios: mixes[endpoint] });

export function setup() {
  return endpoint === 'ping' ? {} : { pages: programPages() };
}

export function ping() {
  const response = http.get(`${BASE_URL}/api/ping`, {
    headers: jsonHeaders(), timeout: TIMEOUT, tags: { name: 'GET /api/ping' },
  });
  check(response, { 'ping 200': (r) => r.status === 200 });
}
export function program(fixture) { getProgram(fixture.pages); }
export function readMe() { getMe(); }
export function createValid() { postTalk(validTalk(), 201); }
export function createInvalid() { postTalk(invalidTalk(), 422); }
