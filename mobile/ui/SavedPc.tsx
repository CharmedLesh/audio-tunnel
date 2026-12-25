import * as Haptics from 'expo-haptics';
import { type ComponentRef, useRef, useState } from 'react';
import { Modal, Pressable, StyleSheet, Text, View } from 'react-native';

import { Icon, Label } from './parts';
import { useText } from './preferences';
import { useColors } from './theme';

type Place = { top: number; left: number; width: number };

/** The PC used last. Press and hold lifts it off the page and offers to remove it, as in Notes. */
export function SavedPc({ name, onRemove }: { name: string; onRemove: () => void }) {
  const c = useColors();
  const t = useText();
  const card = useRef<ComponentRef<typeof View>>(null);
  const [held, setHeld] = useState<Place | null>(null);

  const content = (
    <>
      <Icon name="pc" size={32} color={c.accent} />
      <View style={styles.flex}>
        <Label kind="heading" numberOfLines={1}>{name}</Label>
        <Label kind="small" dim>{t.startPc}</Label>
      </View>
    </>
  );

  function hold() {
    Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium).catch(() => {});
    card.current?.measureInWindow((left, top, width) => setHeld({ left, top, width }));
  }

  return (
    <>
      <Pressable
        ref={card}
        accessibilityActions={[{ name: 'remove', label: t.remove }]}
        onAccessibilityAction={onRemove}
        delayLongPress={350}
        onLongPress={hold}
        style={({ pressed }) => [styles.card, { backgroundColor: c.raised }, pressed && styles.pressed]}>
        {content}
      </Pressable>
      <Modal transparent animationType="fade" visible={held !== null} onRequestClose={() => setHeld(null)}>
        <Pressable accessibilityRole="button" accessibilityLabel={t.cancel} onPress={() => setHeld(null)} style={styles.shade} />
        {held && (
          <View pointerEvents="box-none" style={[styles.lifted, held]}>
            <View style={[styles.card, styles.larger, { backgroundColor: c.raised }]}>{content}</View>
            <Pressable
              accessibilityRole="button"
              onPress={() => {
                setHeld(null);
                onRemove();
              }}
              style={({ pressed }) => [styles.remove, { backgroundColor: pressed ? c.line : c.raised }]}>
              <Text style={[styles.removeText, { color: c.danger }]}>{t.remove}</Text>
              <Icon name="trash" size={20} color={c.danger} />
            </Pressable>
          </View>
        )}
      </Modal>
    </>
  );
}

const styles = StyleSheet.create({
  flex: { flex: 1 },
  card: { flexDirection: 'row', alignItems: 'center', gap: 16, padding: 20, borderRadius: 20 },
  pressed: { opacity: 0.8 }, // not a scale: the lifted copy takes the measured width
  shade: { ...StyleSheet.absoluteFill, backgroundColor: 'rgba(0, 0, 0, 0.6)' },
  lifted: { position: 'absolute', gap: 14 },
  larger: { transform: [{ scale: 1.03 }] },
  remove: { flexDirection: 'row', alignItems: 'center', gap: 24, minHeight: 50, paddingHorizontal: 18, borderRadius: 14, alignSelf: 'flex-start' },
  removeText: { fontSize: 17 },
});
