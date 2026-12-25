export type Link = { host: string; port: number; key: string; /** Computer name, or its address. */ name: string };

/** Reads the link that the PC program shows, e.g. http://192.168.1.15:47800/?k=9d3d64f6e0af11e9&n=OFFICE */
export function parseLink(text: string): Link | null {
  const match =
    /^http:\/\/(\d{1,3}(?:\.\d{1,3}){3}):(\d{1,5})\/\?k=([0-9a-f]{16})(?:&n=([^&\s]{0,200}))?$/.exec(text.trim());
  if (!match) return null;
  const [, host, port, key, name = ''] = match;
  if (host.split('.').some((part) => Number(part) > 255) || Number(port) > 65535) return null;
  return { host, port: Number(port), key, name: decodeName(name) || host };
}

function decodeName(name: string) {
  try {
    return decodeURIComponent(name);
  } catch {
    return '';
  }
}
