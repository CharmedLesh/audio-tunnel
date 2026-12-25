import AsyncStorage from '@react-native-async-storage/async-storage';
import { createContext, type ReactNode, useContext, useEffect, useState } from 'react';
import { useColorScheme } from 'react-native';

import { type Language, texts } from './text';

export type Theme = 'system' | 'light' | 'dark';
type Preferences = { language: Language; theme: Theme };

const KEY = 'preferences';
const defaults: Preferences = { language: 'en', theme: 'system' };

const Context = createContext({ ...defaults, change: (_: Partial<Preferences>) => {} });

/** Shows nothing until the choices are read, so the wrong language never flashes. */
export function PreferencesProvider({ children }: { children: ReactNode }) {
  const [chosen, setChosen] = useState<Preferences | null>(null);

  useEffect(() => {
    AsyncStorage.getItem(KEY)
      .then((saved) => setChosen({ ...defaults, ...JSON.parse(saved ?? '{}') }))
      .catch(() => setChosen(defaults));
  }, []);

  useEffect(() => {
    if (chosen) AsyncStorage.setItem(KEY, JSON.stringify(chosen));
  }, [chosen]);

  if (!chosen) return null;
  const change = (part: Partial<Preferences>) => {
    setChosen((old) => ({ ...defaults, ...old, ...part }));
  };
  return <Context.Provider value={{ ...chosen, change }}>{children}</Context.Provider>;
}

export const usePreferences = () => useContext(Context);
export const useText = () => texts[usePreferences().language];

export function useIsDark() {
  const { theme } = usePreferences();
  const system = useColorScheme();
  return (theme === 'system' ? system : theme) === 'dark';
}
