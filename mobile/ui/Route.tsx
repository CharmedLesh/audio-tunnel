import { StyleSheet, View } from 'react-native';

import type { Stats } from '../modules/tunnel-audio';
import { Icon, type IconName, Label } from './parts';
import { useText } from './preferences';
import { useColors } from './theme';

function Stop({ icon, name }: { icon: IconName; name: string }) {
  const c = useColors();
  return (
    <View style={styles.row}>
      <View style={styles.icon}>
        <Icon name={icon} size={24} color={c.text} />
      </View>
      <Label numberOfLines={1} style={[styles.flex, styles.name]}>{name}</Label>
    </View>
  );
}

function Leg({ what, ms }: { what: string; ms: number | null }) {
  const c = useColors();
  const t = useText();
  return (
    <View style={styles.row}>
      <View style={styles.icon}>
        <View style={[styles.wire, { backgroundColor: c.accent }]} />
      </View>
      <Label kind="small" dim style={styles.flex}>{what}</Label>
      <Label kind="small" style={styles.ms}>{ms === null ? '–' : `${Math.round(ms)} ${t.ms}`}</Label>
    </View>
  );
}

/** Where the sound travels and what each part of the way costs. */
export function Route({ pc, stats, latency }: { pc: string; stats: Stats; latency: number | null }) {
  const c = useColors();
  const t = useText();
  const kind = stats.outputKind;
  const names = { speaker: t.speaker, bluetooth: 'Bluetooth', headphones: t.headphones, other: t.output };
  // Rounded once, so that the parts always add up to the total above.
  const output = Math.round(stats.outputMs);
  const network = latency === null ? null : Math.max(0, Math.round(latency) - output);
  return (
    <View style={[styles.card, { backgroundColor: c.raised }]}>
      <Stop icon="pc" name={pc} />
      <Leg what={t.network} ms={network} />
      <Stop icon="phone" name="iPhone" />
      <Leg what={kind === 'bluetooth' ? 'Bluetooth' : t.output} ms={output} />
      <Stop icon={kind} name={kind === 'speaker' ? names.speaker : stats.output || names[kind]} />
    </View>
  );
}

const styles = StyleSheet.create({
  flex: { flex: 1 },
  card: { borderRadius: 20, paddingVertical: 16, paddingHorizontal: 20 },
  row: { flexDirection: 'row', alignItems: 'center', gap: 14 },
  icon: { width: 28, alignItems: 'center' },
  name: { fontWeight: '600', paddingVertical: 4 },
  wire: { width: 2, height: 30, borderRadius: 1 },
  ms: { fontVariant: ['tabular-nums'], fontWeight: '600' },
});
