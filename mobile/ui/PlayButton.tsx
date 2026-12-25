import { useEffect, useRef, useState } from 'react';
import { AccessibilityInfo, Animated, AppState, Pressable, StyleSheet, View } from 'react-native';

import TunnelAudio from '../modules/tunnel-audio';
import { Icon } from './parts';
import { useText } from './preferences';
import { useColors } from './theme';

const SIZE = 104;
const RINGS = [1.28, 1.62, 2.02];

/** The rings follow the loudness, so it is visible that sound is arriving. */
export function PlayButton({ playing, onPress }: { playing: boolean; onPress: () => void }) {
  const c = useColors();
  const t = useText();
  const level = useRef(new Animated.Value(0)).current;
  const [still, setStill] = useState(false);

  useEffect(() => {
    AccessibilityInfo.isReduceMotionEnabled().then(setStill);
    const subscription = AccessibilityInfo.addEventListener('reduceMotionChanged', setStill);
    return () => subscription.remove();
  }, []);

  useEffect(() => {
    const move = (toValue: number, duration: number) =>
      Animated.timing(level, { toValue, duration, useNativeDriver: true }).start();
    if (!playing || still) {
      move(0, 300);
      return;
    }
    let shown = 0;
    const timer = setInterval(() => {
      if (AppState.currentState !== 'active') return; // saves battery behind the lock screen
      // Rises at once and falls slowly; the square root brings out quiet sound.
      shown = Math.max(Math.sqrt(TunnelAudio.takeLevel()), shown * 0.86);
      move(shown, 90);
    }, 80);
    return () => clearInterval(timer);
  }, [level, playing, still]);

  return (
    <View style={styles.area}>
      {RINGS.map((scale, i) => (
        <Animated.View
          key={scale}
          style={[
            styles.circle,
            styles.ring,
            {
              borderColor: c.accent,
              opacity: level.interpolate({ inputRange: [0, 0.25 + i * 0.2, 1], outputRange: [0.12, 0.2, 0.75 - i * 0.18] }),
              transform: [{ scale: level.interpolate({ inputRange: [0, 1], outputRange: [scale * 0.92, scale * 1.04] }) }],
            },
          ]}
        />
      ))}
      <Pressable
        accessibilityRole="button"
        accessibilityLabel={playing ? t.pause : t.resume}
        onPress={onPress}
        style={({ pressed }) => [styles.circle, { backgroundColor: c.accent }, pressed && { opacity: 0.8 }]}>
        <Icon name={playing ? 'pause' : 'play'} size={44} color={c.onAccent} />
      </Pressable>
    </View>
  );
}

const styles = StyleSheet.create({
  area: { height: SIZE * 2.12, alignItems: 'center', justifyContent: 'center' },
  circle: { width: SIZE, height: SIZE, borderRadius: SIZE / 2, alignItems: 'center', justifyContent: 'center' },
  ring: { position: 'absolute', borderWidth: 1.5 },
});
