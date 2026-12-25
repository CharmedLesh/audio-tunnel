import AsyncStorage from '@react-native-async-storage/async-storage';
import { useCameraPermissions } from 'expo-camera';
import { StatusBar } from 'expo-status-bar';
import { useEffect, useState } from 'react';
import { KeyboardAvoidingView, ScrollView, StyleSheet } from 'react-native';
import { SafeAreaProvider } from 'react-native-safe-area-context';

import { parseLink } from './link';
import TunnelAudio from './modules/tunnel-audio';
import { Home } from './ui/Home';
import { Player } from './ui/Player';
import { Scanner } from './ui/Scanner';
import { PreferencesProvider, useIsDark, useText } from './ui/preferences';
import type { Text } from './ui/text';
import { useColors } from './ui/theme';

const LAST_LINK = 'lastLink';
type Mode = 'loading' | 'home' | 'scanning' | 'playing' | 'paused';

type Problem = keyof Pick<Text, 'badCode' | 'noCamera' | 'busy' | 'failed'>;

export default function App() {
  return (
    <PreferencesProvider>
      <Main />
    </PreferencesProvider>
  );
}

function Main() {
  const c = useColors();
  const t = useText();
  const isDark = useIsDark();
  const [mode, setMode] = useState<Mode>('loading');
  const [link, setLink] = useState('');
  const [problem, setProblem] = useState<Problem | null>(null);
  const error = problem ? t[problem] : '';
  const [permission, requestPermission] = useCameraPermissions();
  const pc = parseLink(link);

  useEffect(() => {
    AsyncStorage.getItem(LAST_LINK)
      .then((saved) => setLink(saved ?? ''))
      .finally(() => setMode('home'));
    const subscription = TunnelAudio.addListener('onPaused', () => setMode('paused'));
    return () => subscription.remove();
  }, []);

  async function connect(text: string) {
    const target = parseLink(text);
    if (!target) {
      setProblem('badCode');
      setMode('home');
      return;
    }
    setProblem(null);
    setLink(text);
    try {
      await TunnelAudio.start(target.host, target.port, target.key);
      setMode('playing');
    } catch (e) {
      console.warn(e);
      setMode('home');
      setProblem('failed');
    }
    await AsyncStorage.setItem(LAST_LINK, text);
  }

  async function scan() {
    setProblem(null);
    const { granted } = permission?.granted ? permission : await requestPermission();
    if (granted) setMode('scanning');
    else setProblem('noCamera');
  }

  async function toggle() {
    setProblem(null);
    if (mode === 'playing') {
      await TunnelAudio.pause(); // reports back through onPaused
      return;
    }
    try {
      await TunnelAudio.resume();
      setMode('playing');
    } catch {
      setProblem('busy');
    }
  }

  async function forget() {
    setProblem(null);
    setLink('');
    await AsyncStorage.removeItem(LAST_LINK);
  }

  async function disconnect() {
    await TunnelAudio.stop();
    setProblem(null);
    setMode('home');
  }

  return (
    <SafeAreaProvider style={{ backgroundColor: c.bg }}>
      <StatusBar style={mode === 'scanning' || isDark ? 'light' : 'dark'} />
      {mode === 'scanning' ? (
        <Scanner onScanned={connect} onCancel={() => setMode('home')} />
      ) : (
        <KeyboardAvoidingView behavior="padding" style={styles.fill}>
          <ScrollView contentContainerStyle={styles.page} keyboardShouldPersistTaps="handled">
            {mode === 'home' && (
              <Home
                saved={pc}
                error={error}
                onScan={scan}
                onConnect={(text) => connect(text ?? link)}
                onRemove={forget}
              />
            )}
            {pc && (mode === 'playing' || mode === 'paused') && (
              <Player pc={pc.name} paused={mode === 'paused'} error={error} onToggle={toggle} onDisconnect={disconnect} />
            )}
          </ScrollView>
        </KeyboardAvoidingView>
      )}
    </SafeAreaProvider>
  );
}

const styles = StyleSheet.create({ fill: { flex: 1 }, page: { flexGrow: 1 } });
