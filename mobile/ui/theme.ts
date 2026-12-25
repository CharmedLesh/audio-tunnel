import { useIsDark } from './preferences';

// Petrol and amber, like the display of a hi-fi receiver.
const dark = { bg: '#0C2730', raised: '#143642', line: '#2A505D', text: '#EEF5F4', dim: '#9DB8BD', accent: '#FFA04D', onAccent: '#2B1400', danger: '#FF8A7D' };
const light: typeof dark = { bg: '#E8EFEE', raised: '#FFFFFF', line: '#C2D2D2', text: '#0C2730', dim: '#4A666E', accent: '#B94A00', onAccent: '#FFFFFF', danger: '#B3261E' };

export type Colors = typeof dark;
export const useColors = (): Colors => (useIsDark() ? dark : light);
