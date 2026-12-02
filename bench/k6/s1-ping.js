// S1 framework floor: GET /api/ping, no DB. Open-loop constant rate.
//   k6 run -e BASE_URL=http://127.0.0.1:58100 -e RATE=500 -e DURATION=60s s1-ping.js
import http from 'k6/http';
import { check } from 'k6';
import { BASE_URL, TIMEOUT, commonOptions, constant, isJson, jsonHeaders, num, str } from './lib.js';

export const options = Object.assign({}, commonOptions, {
  scenarios: { ping: constant(num('RATE', 500), str('DURATION', '60s'), 'ping') },
});

function ok(response) {
  try { return response.json().ok === true; } catch (_) { return false; }
}

export function ping() {
  const response = http.get(`${BASE_URL}/api/ping`, {
    headers: jsonHeaders(), timeout: TIMEOUT, tags: { name: 'GET /api/ping' },
  });
  check(response, {
    'ping 200': (r) => r.status === 200,
    'ping body': (r) => isJson(r) && ok(r),
    'not compressed': (r) => !(r.headers['Content-Encoding'] || ''),
  });
}
