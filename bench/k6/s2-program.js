// S2 realistic read: a random page of a conference's public programme (20 talks per
// page, speaker eager-loaded). The page range is read from page 1 in setup().
//   k6 run -e BASE_URL=... -e SLUG=... -e RATE=200 -e DURATION=60s s2-program.js
import { commonOptions, constant, getProgram, num, programPages, str } from './lib.js';

export const options = Object.assign({}, commonOptions, {
  scenarios: { program: constant(num('RATE', 200), str('DURATION', '60s'), 'program') },
});

export function setup() {
  return { pages: programPages() };
}

export function program(fixture) {
  getProgram(fixture.pages);
}
