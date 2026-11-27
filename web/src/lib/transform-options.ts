export type TransformOptions = {
  crop: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  saturation: number;
  exposure: number;
  temperature: number;
  sharpen: number;
  vignette: number;
  pixelate: number;
  round: number;
  padding: number;
  background: boolean;
  color: string;
  watermark: string;
  watermarkColor: string;
  dither: boolean;
};
export const defaultTransforms = (width: number, height: number): TransformOptions => ({
  crop: false,
  x: 0,
  y: 0,
  width,
  height,
  saturation: 0,
  exposure: 0,
  temperature: 0,
  sharpen: 0,
  vignette: 0,
  pixelate: 0,
  round: 0,
  padding: 0,
  background: false,
  color: '#ffffff',
  watermark: '',
  watermarkColor: '#ffffff',
  dither: false
});
export function transformParams(value: TransformOptions, params: URLSearchParams) {
  if (value.crop) params.set('crop', [value.x, value.y, value.width, value.height].join(','));
  for (const key of [
    'saturation',
    'exposure',
    'temperature',
    'sharpen',
    'vignette',
    'pixelate',
    'round',
    'padding'
  ] as const) {
    if (value[key]) params.set(key, String(value[key]));
  }
  if (value.background) params.set('background', value.color.slice(1));
  if (value.watermark.trim()) {
    params.set('watermark', value.watermark.trim());
    params.set('watermark_color', value.watermarkColor.slice(1) + 'aa');
  }
  if (value.dither) params.set('dither', 'true');
}
