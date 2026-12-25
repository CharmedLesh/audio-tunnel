import { useEffect, useState } from 'react';
import { Linking, Pressable, StyleSheet, View } from 'react-native';

import TunnelAudio, { type Stats } from '../modules/tunnel-audio';
import { Button, Icon, Label } from './parts';
import { PlayButton } from './PlayButton';
import { useText } from './preferences';
import { Screen } from './Screen';
import { Route } from './Route';
import type { Text } from './text';
import { useColors } from './theme';

type Props = { pc: string; paused: boolean; error: string; onToggle: () => void; onDisconnect: () => void };

function verdict(ms: number, t: Text) {
  if (ms <= 45) return t.great;
  if (ms <= 125) return t.good;
  return t.long;
}

export function Player({ pc, paused, error, onToggle, onDisconnect }: Props) {
  const c = useColors();
  const t = useText();
  const ms = (value: number) => (value < 0 ? '–' : `${value.toFixed(1).replace('.', t.decimal)} ${t.ms}`);
  const [stats, setStats] = useState<Stats | null>(null);
  const [latency, setLatency] = useState<number | null>(null);
  const [patience, setPatience] = useState(true);
  const [details, setDetails] = useState(false);

  useEffect(() => {
    const read = async () => {
      const now = await TunnelAudio.getStats();
      setStats(now);
      if (now && now.latencyMs >= 0) {
        // A single reading jumps by the length of one audio packet.
        setLatency((old) => (old === null || Math.abs(old - now.latencyMs) > 30 ? now.latencyMs : old * 0.8 + now.latencyMs * 0.2));
      }
    };
    read();
    const timer = setInterval(read, 500);
    const wait = setTimeout(() => setPatience(false), 4000);
    return () => {
      clearInterval(timer);
      clearTimeout(wait);
    };
  }, []);

  const receiving = stats !== null && stats.sinceAudioMs >= 0 && stats.sinceAudioMs < 1500;
  const disconnect = <Button quiet title={t.disconnect} onPress={onDisconnect} />;

  if (!receiving && !paused) {
    if (patience) {
      return (
        <Screen actions={disconnect}>
          <View style={styles.center}>
            <Label kind="title" style={styles.centered}>{t.connecting}</Label>
            <Label dim style={styles.centered}>{pc}</Label>
          </View>
        </Screen>
      );
    }
    return (
      <Screen
        actions={
          <>
            <Button title={t.openSettings} onPress={() => Linking.openSettings()} />
            {disconnect}
          </>
        }>
        <Label kind="title" accessibilityRole="header">{t.noSound(pc)}</Label>
        <Label dim>{t.willRetry}</Label>
        <View style={styles.checks}>
          {t.checks.map((check) => (
            <View key={check} style={styles.check}>
              <View style={[styles.dot, { backgroundColor: c.accent }]} />
              <Label style={styles.flex}>{check}</Label>
            </View>
          ))}
        </View>
      </Screen>
    );
  }

  const shown = paused ? null : latency;
  const rows: [string, string][] = stats
    ? [
        [t.rtt, ms(stats.rttMs)],
        [t.jitter, ms(stats.jitterMs)],
        [t.buffer, ms(stats.bufferMs)],
        [t.dropouts, String(stats.underruns)],
        [t.lost, `${Math.round(stats.lostFrames / 48)} ${t.ms}`],
      ]
    : [];

  return (
    <Screen actions={disconnect}>
      <PlayButton playing={!paused} onPress={onToggle} />
      <View style={styles.summary}>
        <Label style={styles.latency}>{paused ? t.paused : shown === null ? '–' : `${Math.round(shown)} ${t.ms}`}</Label>
        <Label dim style={styles.centered}>
          {paused ? t.pausedNote : shown === null ? t.measuring : verdict(shown, t)}
        </Label>
        {error !== '' && <Label accessibilityRole="alert" style={[styles.centered, { color: c.accent }]}>{error}</Label>}
      </View>
      {stats && <Route pc={pc} stats={stats} latency={shown} />}
      <View>
        <Pressable
          accessibilityRole="button"
          accessibilityState={{ expanded: details }}
          onPress={() => setDetails(!details)}
          style={styles.toggle}>
          <Label kind="small" dim>{t.details}</Label>
          <Icon name={details ? 'up' : 'down'} size={16} color={c.dim} />
        </Pressable>
        {details &&
          rows.map(([name, value]) => (
            <View key={name} style={[styles.detail, { borderColor: c.line }]}>
              <Label kind="small">{name}</Label>
              <Label kind="small" style={styles.number}>{value}</Label>
            </View>
          ))}
      </View>
    </Screen>
  );
}

const styles = StyleSheet.create({
  flex: { flex: 1 },
  center: { flex: 1, justifyContent: 'center', gap: 8 },
  centered: { textAlign: 'center' },
  checks: { gap: 16 },
  check: { flexDirection: 'row', gap: 14 },
  dot: { width: 8, height: 8, borderRadius: 4, marginTop: 8 },
  summary: { alignItems: 'center', gap: 4 },
  latency: { fontSize: 52, lineHeight: 58, fontWeight: '700', letterSpacing: -1, fontVariant: ['tabular-nums'] },
  toggle: { flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 8, minHeight: 44 },
  detail: { flexDirection: 'row', justifyContent: 'space-between', paddingVertical: 12, borderTopWidth: StyleSheet.hairlineWidth },
  number: { fontVariant: ['tabular-nums'], fontWeight: '600' },
});
