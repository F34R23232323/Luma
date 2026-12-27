// Read the first video track's average sample rate. The browser remains the
// authority for dimensions, duration and decoding. Never follow data references.
export async function mp4FrameRate(file: File): Promise<number | null> {
  if (!/\.(mp4|m4v)$/i.test(file.name)) return null;
  const data = new DataView(await file.arrayBuffer());
  type Box = { start: number; end: number };
  let remaining = 10000;
  function* boxes(parent: Box, type: string): Generator<Box> {
    for (let p = parent.start; p + 8 <= parent.end && remaining-- > 0;) {
      const size = data.getUint32(p);
      const start = p + (size === 1 ? 16 : 8);
      if (start > parent.end) return;
      const end =
        size === 0 ? parent.end : p + (size === 1 ? Number(data.getBigUint64(p + 8)) : size);
      if (end < start || end > parent.end) return;
      if (String.fromCharCode(...new Uint8Array(data.buffer, p + 4, 4)) === type)
        yield { start, end };
      p = end;
    }
  }
  function child(parent: Box | undefined, type: string): Box | undefined {
    if (parent) return boxes(parent, type).next().value;
  }
  const movie = child({ start: 0, end: data.byteLength }, 'moov');
  if (!movie) return null;
  for (const track of boxes(movie, 'trak')) {
    const media = child(track, 'mdia');
    const handler = child(media, 'hdlr');
    if (
      !handler ||
      handler.start + 12 > handler.end ||
      data.getUint32(handler.start + 8) !== 0x76696465
    )
      continue; // vide
    const header = child(media, 'mdhd');
    const times = child(child(child(media, 'minf'), 'stbl'), 'stts');
    if (!header || header.start >= header.end || !times || times.start + 8 > times.end) return null;
    const scaleAt = header.start + (data.getUint8(header.start) === 1 ? 20 : 12);
    if (scaleAt + 4 > header.end) return null;
    const scale = data.getUint32(scaleAt);
    const entries = data.getUint32(times.start + 4);
    if (entries > 100000 || times.start + 8 + entries * 8 > times.end) return null;
    let frames = 0,
      ticks = 0;
    for (let i = 0; i < entries; i++) {
      const at = times.start + 8 + i * 8;
      const count = data.getUint32(at);
      frames += count;
      ticks += count * data.getUint32(at + 4);
    }
    const fps = (frames * scale) / ticks;
    return Number.isSafeInteger(ticks) && fps >= 1 && fps <= 1000 ? fps : null;
  }
  return null;
}
