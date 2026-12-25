import { useState } from 'react';
import { Modal, Pressable, StyleSheet, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { Button, Icon, Label } from './parts';
import { type Theme, usePreferences, useText } from './preferences';
import type { Language } from './text';
import { useColors } from './theme';

type ChoiceProps<T extends string> = { name: string; value: T; options: [T, string][]; onChange: (value: T) => void };

function Choice<T extends string>({ name, value, options, onChange }: ChoiceProps<T>) {
  const c = useColors();
  return (
    <View style={styles.group}>
      <Label kind="small" dim>{name}</Label>
      <View accessibilityRole="radiogroup" accessibilityLabel={name} style={[styles.choice, { backgroundColor: c.raised }]}>
        {options.map(([option, title]) => {
          const checked = option === value;
          return (
            <Pressable
              key={option}
              accessibilityRole="radio"
              accessibilityState={{ checked }}
              onPress={() => onChange(option)}
              style={[styles.option, checked && { backgroundColor: c.accent }]}>
              <Text
                adjustsFontSizeToFit
                numberOfLines={1}
                style={[styles.optionText, { color: checked ? c.onAccent : c.text }]}>
                {title}
              </Text>
            </Pressable>
          );
        })}
      </View>
    </View>
  );
}

/** The gear button and the sheet it opens. */
export function Settings() {
  const c = useColors();
  const t = useText();
  const insets = useSafeAreaInsets();
  const { language, theme, change } = usePreferences();
  const [open, setOpen] = useState(false);
  return (
    <>
      <Pressable accessibilityRole="button" accessibilityLabel={t.settings} onPress={() => setOpen(true)} style={styles.gear}>
        <Icon name="settings" size={24} color={c.dim} />
      </Pressable>
      <Modal animationType="slide" presentationStyle="pageSheet" visible={open} onRequestClose={() => setOpen(false)}>
        <View style={[styles.sheet, { backgroundColor: c.bg, paddingBottom: insets.bottom + 12 }]}>
          <Label kind="title" accessibilityRole="header">{t.settings}</Label>
          <Choice<Theme>
            name={t.theme}
            value={theme}
            options={[['system', t.system], ['light', t.light], ['dark', t.dark]]}
            onChange={(value) => change({ theme: value })}
          />
          <Choice<Language>
            name={t.language}
            value={language}
            options={[['en', 'English'], ['uk', 'Українська'], ['ru', 'Русский']]}
            onChange={(value) => change({ language: value })}
          />
          <View style={styles.space} />
          <Button title={t.done} onPress={() => setOpen(false)} />
        </View>
      </Modal>
    </>
  );
}

const styles = StyleSheet.create({
  gear: { width: 44, height: 44, alignItems: 'center', justifyContent: 'center' },
  sheet: { flex: 1, paddingTop: 32, paddingHorizontal: 24, gap: 24 },
  group: { gap: 8 },
  choice: { flexDirection: 'row', borderRadius: 14, padding: 4, gap: 4 },
  option: { flex: 1, minHeight: 44, paddingHorizontal: 4, borderRadius: 10, alignItems: 'center', justifyContent: 'center' },
  optionText: { fontSize: 15, fontWeight: '600' },
  space: { flex: 1 },
});
