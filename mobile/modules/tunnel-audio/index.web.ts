// Stands in for the native module when the interface is previewed in a browser.
// Pick a situation with ?scene=speaker, bluetooth, waiting or lost.
import type { Stats } from './index';

const scene = new URLSearchParams(globalThis.location?.search).get('scene') ?? 'speaker';
const listeners = new Set<() => void>();
let started = 0;

const speaker: Stats = {
  rttMs: 2.3, jitterMs: 1.7, latencyMs: 20, sinceAudioMs: 4, bufferMs: 9.6, outputMs: 15.3,
  underruns: 0, lostFrames: 0, output: 'Speaker', outputKind: 'speaker',
};
const scenes: Record<string, Stats> = {
  speaker,
  bluetooth: { ...speaker, latencyMs: 118, bufferMs: 34, outputMs: 88.3, underruns: 4, lostFrames: 480, output: 'HiFuture Ripple', outputKind: 'bluetooth' },
  waiting: { ...speaker, rttMs: -1, jitterMs: -1, latencyMs: -1, sinceAudioMs: -1, bufferMs: 0 },
  lost: { ...speaker, sinceAudioMs: 6000 },
};

export default {
  addListener(_: 'onPaused', listener: () => void) {
    listeners.add(listener);
    return { remove: () => listeners.delete(listener) };
  },
  async start() { started = Date.now(); },
  async stop() { started = 0; },
  async pause() { listeners.forEach((l) => l()); },
  async resume() {},
  async getStats() { return started ? scenes[scene] : null; },
  takeLevel: () => (scene === 'waiting' || scene === 'lost' ? 0 : 0.25 + 0.6 * Math.abs(Math.sin(Date.now() / 210)) * Math.random()),
};
