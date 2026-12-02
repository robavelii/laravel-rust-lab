// S3 authenticated mix, open loop at RATE requests per second in total:
//   35% programme reads, 35% GET /me      (70% reads)
//   20% valid talk submissions -> 201
//   10% invalid submissions    -> 422 (counted as expected, not failed)
//   k6 run -e BASE_URL=... -e TOKEN=... -e SLUG=... -e RATE=200 -e DURATION=60s s3-mixed.js
import {
  commonOptions, constant, getMe, getProgram, invalidTalk, num, postTalk, programPages, str, validTalk,
} from './lib.js';

const rate = num('RATE', 200);
const duration = str('DURATION', '60s');

export const options = Object.assign({}, commonOptions, {
  scenarios: {
    read_program: constant(rate, duration, 'readProgram', 35),
    read_me: constant(rate, duration, 'readMe', 35),
    create_valid: constant(rate, duration, 'createValid', 20),
    create_invalid: constant(rate, duration, 'createInvalid', 10),
  },
});

export function setup() {
  if (!__ENV.TOKEN) throw new Error('Set TOKEN (bench/scripts/make-token.sh)');
  return { pages: programPages() };
}

export function readProgram(fixture) { getProgram(fixture.pages); }
export function readMe() { getMe(); }
export function createValid() { postTalk(validTalk(), 201); }
export function createInvalid() { postTalk(invalidTalk(), 422); }
