// S6 WebSocket fan-out: CONNECTIONS clients (VUS k6 VUs, each opening CONNECTIONS / VUS sockets) connect to Reverb (Pusher protocol) over RAMP,
// subscribe to the public `bench` channel and stay connected until the end. While they
// hold, `app bench:broadcast` publishes timestamped `tick` messages through the app's
// broadcaster; each client records now - sent_at_ms as fanout_latency.
//
//   k6 run -e WS_URL=ws://127.0.0.1:58180/app/podium-bench-key -e CONNECTIONS=5000 -e VUS=50 -e RAMP_S=60 -e HOLD_S=90 s6-fanout.js
import { WebSocket } from 'k6/websockets';
import { Counter, Trend } from 'k6/metrics';
import { num, str } from './lib.js';

const connections = num('CONNECTIONS', 5000);
const vus = num('VUS', 50);
const perVu = Math.ceil(connections / vus);
const rampMs = num('RAMP_S', 60) * 1000;
const holdMs = num('HOLD_S', 90) * 1000;
const url = `${str('WS_URL', 'ws://127.0.0.1:58180/app/podium-bench-key')}?protocol=7&client=k6&version=1.0`;

const latency = new Trend('fanout_latency', true);
const received = new Counter('fanout_received');
const subscribed = new Counter('ws_subscribed');
const failed = new Counter('ws_errors');

export const options = {
  scenarios: {
    fanout: { executor: 'per-vu-iterations', vus, iterations: 1, maxDuration: `${(rampMs + holdMs) / 1000 + 60}s` },
  },
  setupTimeout: '10s',
};

export function setup() {
  return { start: Date.now() };
}

export default function (data) {
  const closeAt = data.start + rampMs + holdMs;

  for (let i = 0; i < perVu; i++) {
    // Spread every connection evenly over the ramp, then hold until a shared deadline...
    const index = (__VU - 1) * perVu + i;
    if (index >= connections) break;
    connect(index, data.start + (index / connections) * rampMs, closeAt);
  }
}

function connect(index, connectAt, closeAt) {
  setTimeout(() => {
    const ws = new WebSocket(url);
    let closing = false;

    ws.onmessage = (message) => {
      const event = JSON.parse(message.data);

      if (event.event === 'pusher:connection_established') {
        ws.send(JSON.stringify({ event: 'pusher:subscribe', data: { channel: 'bench' } }));
      } else if (event.event === 'pusher_internal:subscription_succeeded') {
        subscribed.add(1);
      } else if (event.event === 'pusher:ping') {
        ws.send(JSON.stringify({ event: 'pusher:pong', data: {} }));
      } else if (event.event === 'tick') {
        const payload = typeof event.data === 'string' ? JSON.parse(event.data) : event.data;
        latency.add(Date.now() - payload.sent_at_ms);
        received.add(1);
      }
    };
    ws.onerror = () => {
      if (!closing) failed.add(1);
    };

    setTimeout(() => {
      closing = true;
      ws.close();
    }, Math.max(closeAt - Date.now(), 1000));
  }, Math.max(connectAt - Date.now(), 0));
}
