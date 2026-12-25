import { useState } from 'react';
import { StyleSheet, TextInput, View } from 'react-native';

import type { Link } from '../link';
import { Button, Label } from './parts';
import { useIsDark, useText } from './preferences';
import { SavedPc } from './SavedPc';
import { Screen } from './Screen';
import { useColors } from './theme';

type Props = {
  saved: Link | null;
  error: string;
  onConnect: (link?: string) => void;
  onScan: () => void;
  onRemove: () => void;
};

export function Home({ saved: known, error, onConnect, onScan, onRemove }: Props) {
  const c = useColors();
  const t = useText();
  const isDark = useIsDark();
  const [adding, setAdding] = useState(false);
  const [typing, setTyping] = useState(false);
  const [text, setText] = useState('');
  const saved = adding ? null : known;

  return (
    <Screen
      actions={
        <>
          {saved ? (
            <>
              <Button title={t.connect} onPress={() => onConnect()} />
              <Button quiet title={t.otherPc} onPress={() => setAdding(true)} />
            </>
          ) : typing ? (
            <>
              <Button title={t.connect} onPress={() => onConnect(text)} />
              <Button quiet title={t.scan} onPress={onScan} />
            </>
          ) : (
            <>
              <Button title={t.scan} onPress={onScan} />
              <Button quiet title={t.typeLink} onPress={() => setTyping(true)} />
            </>
          )}
          {adding && (
            <Button
              quiet
              title={t.backTo(known?.name ?? '')}
              onPress={() => {
                setAdding(false);
                setTyping(false);
              }}
            />
          )}
        </>
      }>
      <Label kind="title" accessibilityRole="header">
        {t.title}
      </Label>
      {saved ? (
        <SavedPc name={saved.name} onRemove={onRemove} />
      ) : (
        <View style={styles.steps}>
          {t.steps.map((step, i) => (
            <View key={step} style={styles.step}>
              <Label kind="heading" style={[styles.number, { color: c.accent }]}>{i + 1}</Label>
              <Label style={styles.flex}>{step}</Label>
            </View>
          ))}
        </View>
      )}
      {typing && (
        <TextInput
          accessibilityLabel={t.linkLabel}
          autoCapitalize="none"
          autoCorrect={false}
          autoFocus
          keyboardAppearance={isDark ? 'dark' : 'light'}
          keyboardType="url"
          onChangeText={setText}
          onSubmitEditing={() => onConnect(text)}
          placeholder="http://192.168…"
          placeholderTextColor={c.dim}
          returnKeyType="go"
          style={[styles.input, { color: c.text, backgroundColor: c.raised, borderColor: c.line }]}
          value={text}
        />
      )}
      {error !== '' && <Label accessibilityRole="alert" style={{ color: c.accent }}>{error}</Label>}
    </Screen>
  );
}

const styles = StyleSheet.create({
  flex: { flex: 1 },
  steps: { gap: 20, marginTop: 8 },
  step: { flexDirection: 'row', gap: 16 },
  number: { width: 20, lineHeight: 24 },
  input: { borderWidth: 1, borderRadius: 14, padding: 16, fontSize: 17 },
});
