import type { ReactNode } from 'react';
import { StyleSheet, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { Settings } from './Settings';

/** Content on top, actions within thumb reach at the bottom. */
export function Screen({ children, actions }: { children: ReactNode; actions: ReactNode }) {
  const insets = useSafeAreaInsets();
  return (
    <View style={[styles.screen, { paddingTop: insets.top + 24, paddingBottom: insets.bottom + 12 }]}>
      <View style={styles.content}>{children}</View>
      <View style={styles.actions}>{actions}</View>
      <View style={[styles.settings, { top: insets.top + 12 }]}>
        <Settings />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  screen: { flexGrow: 1, paddingHorizontal: 24, gap: 24, width: '100%', maxWidth: 520, alignSelf: 'center' },
  content: { flex: 1, gap: 24 },
  actions: { gap: 4 },
  settings: { position: 'absolute', right: 14 },
});
