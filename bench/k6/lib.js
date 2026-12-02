// Shared helpers for the S1-S7 scripts. Contract: ../CONTRACT.md
//
// Env (all optional unless noted):
//   BASE_URL  origin of the contender, no trailing slash (default http://127.0.0.1:58100)
//   TOKEN     bearer token from scripts/make-token.sh (required by s3-mixed)
//   SLUG      conference slug (default rustconf-addis)
//   RATE      requests per second (each script has its own default)
//   DURATION  k6 duration string such as 30s or 5m (each script has its own default)
import http from 'k6/http';
import { check } from 'k6';

export const BASE_URL = (__ENV.BASE_URL || 'http://127.0.0.1:58100').replace(/\/+$/, '');
export const TOKEN = __ENV.TOKEN || '';
export const SLUG = __ENV.SLUG || 'rustconf-addis';
export const TIMEOUT = '5s';

export function num(name, fallback) {
  const value = __ENV[name];
  if (value === undefined || value === '') return fallback;
  const parsed = Number(value);
  if (!Number.isFinite(parsed) || parsed <= 0) throw new Error(`${name} must be a positive number`);
  return parsed;
}

export function str(name, fallback) {
  return __ENV[name] || fallback;
}

// Open-loop constant rate. `share` is a percentage of RATE, expressed per 100 s so
// fractional rates (for example 20% of 1 RPS) stay exact, as in Laravel's script.
export function constant(rate, duration, exec, share = 100, extra = {}) {
  return Object.assign({
    executor: 'constant-arrival-rate',
    exec,
    rate: rate * share,
    timeUnit: '100s',
    duration,
    preAllocatedVUs: Math.max(1, Math.ceil((200 * share) / 100)),
    maxVUs: Math.max(2, Math.ceil((1500 * share) / 100)),
    gracefulStop: TIMEOUT,
    tags: { phase: 'load', operation: exec },
  }, extra);
}

export const commonOptions = {
  maxRedirects: 0,
  discardResponseBodies: false,
  systemTags: ['proto', 'status', 'method', 'name', 'group', 'scenario', 'check',
    'expected_response', 'error', 'error_code'],
  summaryTrendStats: ['avg', 'min', 'med', 'max', 'p(50)', 'p(90)', 'p(95)', 'p(99)', 'p(99.9)'],
  setupTimeout: '30s',
  // No abort thresholds: overload is part of the measurement.
};

// No contender may spend CPU on response compression (CONTRACT.md), so every request
// asks for the identity encoding explicitly instead of relying on client defaults.
export const NO_COMPRESSION = { 'Accept-Encoding': 'identity' };

export function jsonHeaders(auth = false) {
  const headers = Object.assign({ Accept: 'application/json' }, NO_COMPRESSION);
  if (auth) {
    if (!TOKEN) throw new Error('Set TOKEN (see bench/scripts/make-token.sh)');
    headers.Authorization = `Bearer ${TOKEN}`;
  }
  return headers;
}

function body(response) {
  try { return response.json(); } catch (_) { return null; }
}

export function isJson(response) {
  return (response.headers['Content-Type'] || '').toLowerCase().startsWith('application/json');
}

// Reads page 1 of the programme and returns the number of pages.
export function programPages() {
  const response = http.get(`${BASE_URL}/api/v1/conferences/${SLUG}/program`, {
    headers: jsonHeaders(), timeout: TIMEOUT, tags: { name: 'setup_program', phase: 'setup' },
  });
  const page = body(response);
  if (response.status !== 200 || !page || !Array.isArray(page.data)) {
    throw new Error(`Programme for ${SLUG} not readable: HTTP ${response.status}`);
  }
  let last = page.last_page;
  if (!Number.isSafeInteger(last)) {
    last = Number.isSafeInteger(page.total) && page.per_page ? Math.ceil(page.total / page.per_page) : 1;
  }
  if (page.data.length === 0) throw new Error(`Programme for ${SLUG} is empty; seed accepted talks`);
  return Math.max(1, last);
}

export function getProgram(pages) {
  const page = 1 + Math.floor(Math.random() * pages);
  const response = http.get(`${BASE_URL}/api/v1/conferences/${SLUG}/program?page=${page}`, {
    headers: jsonHeaders(), timeout: TIMEOUT,
    tags: { name: 'GET /api/v1/conferences/{slug}/program' },
  });
  const data = body(response);
  check(response, {
    'program 200': (r) => r.status === 200,
    'program page': () => !!data && Array.isArray(data.data) && data.data.length <= 20 &&
      data.data.every((talk) => talk && Number.isSafeInteger(talk.id) && typeof talk.title === 'string' &&
        talk.speaker && typeof talk.speaker === 'object' && Number.isSafeInteger(talk.speaker.id) &&
        !('password' in talk.speaker) && !('password_hash' in talk.speaker)),
    'not compressed': (r) => !(r.headers['Content-Encoding'] || ''),
  });
  return response;
}

export function getMe() {
  const response = http.get(`${BASE_URL}/api/v1/me`, {
    headers: jsonHeaders(true), timeout: TIMEOUT, tags: { name: 'GET /api/v1/me' },
  });
  const data = body(response);
  check(response, {
    'me 200': (r) => r.status === 200,
    'not compressed': (r) => !(r.headers['Content-Encoding'] || ''),
    'me user': () => !!data && Number.isSafeInteger((data.data || data).id),
  });
  return response;
}

const LEVELS = ['beginner', 'intermediate', 'advanced'];
const FORMATS = ['talk', 'workshop', 'lightning'];
const WORDS = ['rust', 'laravel', 'axum', 'tokio', 'postgres', 'queues', 'cache', 'http', 'testing', 'ops'];

function pick(list) { return list[Math.floor(Math.random() * list.length)]; }

export function validTalk() {
  const tags = [...new Set(Array.from({ length: Math.floor(Math.random() * 6) }, () => pick(WORDS)))];
  return {
    title: `Bench talk ${Math.random().toString(36).slice(2, 10)} on ${pick(WORDS)}`,
    summary: `A benchmark submission about ${pick(WORDS)} and ${pick(WORDS)}. `.repeat(1 + Math.floor(Math.random() * 8)),
    level: pick(LEVELS),
    format: pick(FORMATS),
    tags,
  };
}

// Each variant breaks exactly one rule from the contract.
export function invalidTalk() {
  const talk = validTalk();
  switch (Math.floor(Math.random() * 6)) {
    case 0: delete talk.title; break;
    case 1: talk.title = 'x'.repeat(256); break;
    case 2: talk.level = 'expert'; break;
    case 3: talk.format = 'keynote'; break;
    case 4: talk.tags = ['a', 'b', 'c', 'd', 'e', 'f']; break;
    default: talk.summary = ''; break;
  }
  return talk;
}

export function postTalk(payload, expected) {
  const response = http.post(`${BASE_URL}/api/v1/conferences/${SLUG}/talks`, JSON.stringify(payload), {
    headers: Object.assign({ 'Content-Type': 'application/json' }, jsonHeaders(true)),
    timeout: TIMEOUT,
    tags: { name: `POST /api/v1/conferences/{slug}/talks (${expected})` },
    // A 422 is the expected answer to an invalid payload, not a failed request.
    responseCallback: http.expectedStatuses(expected),
  });
  const data = body(response);
  if (expected === 201) {
    check(response, { 'create 201': (r) => r.status === 201 });
  } else {
    check(response, {
      'invalid 422': (r) => r.status === 422,
      'invalid has errors': () => !!data && typeof data.errors === 'object',
    });
  }
  return response;
}
