import { NativeModule, requireNativeModule } from 'expo';

export type Stats = {
  /** -1 in any of these means "not known yet". */
  rttMs: number;
  jitterMs: number;
  latencyMs: number;
  sinceAudioMs: number;
  bufferMs: number;
  outputMs: number;
  underruns: number;
  lostFrames: number;
  /** Name of the speaker or headphones in use. */
  output: string;
  outputKind: 'speaker' | 'bluetooth' | 'headphones' | 'other';
};

declare class TunnelAudioModule extends NativeModule<{ onPaused: () => void }> {
  start(host: string, port: number, key: string): Promise<void>;
  stop(): Promise<void>;
  pause(): Promise<void>;
  resume(): Promise<void>;
  getStats(): Promise<Stats | null>;
  /** Highest sample played since the last call, 0 to 1. */
  takeLevel(): number;
}

export default requireNativeModule<TunnelAudioModule>('TunnelAudio');
