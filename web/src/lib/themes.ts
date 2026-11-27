export const themes = [
  { id: 'midnight', name: 'Midnight', background: '#101116', accent: '#b7a1ff' },
  { id: 'amoled', name: 'AMOLED Black', background: '#000000', accent: '#b7a1ff' },
  { id: 'arctic', name: 'Arctic', background: '#edf4f7', accent: '#397a96' },
  { id: 'obsidian', name: 'Obsidian', background: '#181817', accent: '#d7bb8f' },
  { id: 'aurora', name: 'Aurora', background: '#0c1b1a', accent: '#8dd9be' },
  { id: 'purple-glass', name: 'Purple Glass', background: '#191326', accent: '#ceb1ff' },
  { id: 'ocean', name: 'Ocean', background: '#0a1820', accent: '#80c6d9' },
  { id: 'light', name: 'Light', background: '#f3f2f7', accent: '#7760bf' },
  {
    id: 'system',
    name: 'System Default',
    background: 'linear-gradient(125deg,#f3f2f7 50%,#101116 50%)',
    accent: '#b7a1ff'
  }
] as const;
export function validTheme(value: unknown): string {
  return themes.some((t) => t.id === value) ? String(value) : 'midnight';
}
export function bounded(value: unknown, min: number, max: number, fallback: number): number {
  const number = Number(value);
  return Number.isFinite(number) ? Math.min(max, Math.max(min, number)) : fallback;
}
