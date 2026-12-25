import { CameraView } from 'expo-camera';
import { useRef } from 'react';
import { StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { Button, Label } from './parts';
import { useText } from './preferences';
import { useColors } from './theme';

export function Scanner({ onScanned, onCancel }: { onScanned: (text: string) => void; onCancel: () => void }) {
  const c = useColors();
  const t = useText();
  const insets = useSafeAreaInsets();
  const done = useRef(false);
  return (
    <View style={styles.screen}>
      <CameraView
        style={StyleSheet.absoluteFill}
        barcodeScannerSettings={{ barcodeTypes: ['qr'] }}
        onBarcodeScanned={({ data }) => {
          if (done.current) return;
          done.current = true;
          onScanned(data);
        }}
      />
      <View style={styles.middle}>
        <View style={[styles.frame, { borderColor: c.accent }]} />
      </View>
      <View style={[styles.panel, { backgroundColor: c.bg, paddingBottom: insets.bottom + 12 }]}>
        <Label kind="heading" style={styles.text}>{t.aim}</Label>
        <Button quiet title={t.cancel} onPress={onCancel} />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1, backgroundColor: '#000' },
  middle: { flex: 1, alignItems: 'center', justifyContent: 'center' },
  frame: { width: 240, height: 240, borderRadius: 28, borderWidth: 3 },
  panel: { padding: 24, gap: 8, borderTopLeftRadius: 28, borderTopRightRadius: 28 },
  text: { textAlign: 'center' },
});
