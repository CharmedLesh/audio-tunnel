// Connects like the phone does and reports packet size, delay and jitter.
// Usage: node tools/measure.mjs "<link printed by audio-tunnel>" [seconds]
const url = new URL(process.argv[2]);
const seconds = Number(process.argv[3] ?? 8);
const ws = new WebSocket(`ws://${url.host}/ws${url.search}`);
ws.binaryType = 'arraybuffer';
const packets = [], pings = [], sizes = new Map();
let rate = 0, peak = 0;
ws.onmessage = ({ data }) => {
  const now = performance.now(), v = new DataView(data), time = v.getFloat64(8, true);
  if (v.getUint32(0, true) === 1) {
    const sent = v.getFloat64(16, true);
    pings.push({ rtt: now - sent, offset: time - (sent + now) / 2 });
    return;
  }
  rate = v.getUint32(4, true);
  const pcm = new Int16Array(data, 16);
  for (const s of pcm) peak = Math.max(peak, Math.abs(s));
  sizes.set(pcm.length / 2, (sizes.get(pcm.length / 2) ?? 0) + 1);
  packets.push({ now, time });
};
ws.onerror = () => { console.error('connection failed'); process.exit(1); };
ws.onopen = () => {
  const timer = setInterval(() => ws.send(new Float64Array([performance.now()]).buffer), 100);
  setTimeout(() => {
    clearInterval(timer);
    ws.close();
    const best = pings.reduce((a, b) => (b.rtt < a.rtt ? b : a));
    const stats = l => { l.sort((a, b) => a - b); const p = q => l[Math.min(l.length - 1, Math.floor(l.length * q))].toFixed(2); return `p50=${p(.5)} p99=${p(.99)} max=${p(1)}`; };
    console.log('rate', rate, 'packets', packets.length, 'frames per packet', Object.fromEntries(sizes), 'peak', peak);
    console.log('capture -> receive, ms:', stats(packets.map(p => p.now - (p.time - best.offset))));
    console.log('between captures, ms:  ', stats(packets.slice(1).map((p, i) => p.time - packets[i].time)));
    process.exit(0);
  }, seconds * 1000);
};
