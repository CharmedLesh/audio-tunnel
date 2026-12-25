import { SymbolView, type SymbolViewProps } from 'expo-symbols';
import { Pressable, StyleSheet, Text, type TextProps } from 'react-native';

import { useColors } from './theme';

const icons = {
  pc: { ios: 'desktopcomputer', web: 'desktop_windows' },
  phone: { ios: 'iphone', web: 'smartphone' },
  speaker: { ios: 'speaker.wave.2.fill', web: 'volume_up' },
  bluetooth: { ios: 'hifispeaker.fill', web: 'speaker' },
  headphones: { ios: 'headphones', web: 'headphones' },
  other: { ios: 'speaker.wave.2.fill', web: 'volume_up' },
  play: { ios: 'play.fill', web: 'play_arrow' },
  pause: { ios: 'pause.fill', web: 'pause' },
  down: { ios: 'chevron.down', web: 'keyboard_arrow_down' },
  up: { ios: 'chevron.up', web: 'keyboard_arrow_up' },
  trash: { ios: 'trash', web: 'delete' },
  settings: { ios: 'gearshape', web: 'settings' },
} satisfies Record<string, SymbolViewProps['name']>;
export type IconName = keyof typeof icons;

export const Icon = ({ name, size, color }: { name: IconName; size: number; color: string }) => (
  <SymbolView name={icons[name]} size={size} tintColor={color} />
);

type Kind = 'title' | 'heading' | 'body' | 'small';
export function Label({ kind = 'body', dim, style, ...props }: TextProps & { kind?: Kind; dim?: boolean }) {
  const c = useColors();
  return <Text {...props} style={[styles[kind], { color: dim ? c.dim : c.text }, style]} />;
}

export function Button({ title, onPress, quiet }: { title: string; onPress: () => void; quiet?: boolean }) {
  const c = useColors();
  return (
    <Pressable
      accessibilityRole="button"
      onPress={onPress}
      style={({ pressed }) => [styles.button, !quiet && { backgroundColor: c.accent }, pressed && styles.pressed]}>
      <Text style={[styles.buttonText, { color: quiet ? c.accent : c.onAccent }]}>{title}</Text>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  title: { fontSize: 32, lineHeight: 38, fontWeight: '700', letterSpacing: -0.5 },
  heading: { fontSize: 20, lineHeight: 26, fontWeight: '600' },
  body: { fontSize: 17, lineHeight: 24 },
  small: { fontSize: 15, lineHeight: 20 },
  button: { minHeight: 52, borderRadius: 26, paddingHorizontal: 24, alignItems: 'center', justifyContent: 'center' },
  buttonText: { fontSize: 17, fontWeight: '600', textAlign: 'center' },
  pressed: { opacity: 0.65 },
});
