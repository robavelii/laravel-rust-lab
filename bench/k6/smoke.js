// Sanity check for the k6 setup: hits the Mailpit UI, which is always up after `make up`.
import http from 'k6/http';
import { check } from 'k6';

export const options = { vus: 2, duration: '3s', thresholds: { checks: ['rate==1'] } };

export default function () {
  const res = http.get('http://127.0.0.1:58025/');
  check(res, { 'status 200': (r) => r.status === 200 });
}
