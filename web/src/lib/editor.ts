export type Point = { x: number; y: number };
export type Edit = {
  id: string;
  kind: string;
  name: string;
  visible: boolean;
  color: string;
  size: number;
  opacity: number;
  start: Point;
  end: Point;
  points?: Point[];
  text?: string;
  width?: number;
  height?: number;
  brightness?: number;
  contrast?: number;
  saturation?: number;
};
export function dimensions(width: number, height: number) {
  if (
    !Number.isInteger(width) ||
    !Number.isInteger(height) ||
    width < 1 ||
    height < 1 ||
    width > 8192 ||
    height > 8192 ||
    width * height > 16000000
  )
    throw new Error('Editor dimensions must fit within 8,192 pixels per side and 16 megapixels.');
}
function snapshot(canvas: HTMLCanvasElement) {
  const copy = document.createElement('canvas');
  copy.width = canvas.width;
  copy.height = canvas.height;
  copy.getContext('2d')!.drawImage(canvas, 0, 0);
  return copy;
}
export function paint(canvas: HTMLCanvasElement, op: Edit) {
  if (!op.visible) return;
  let ctx = canvas.getContext('2d')!;
  const x = Math.max(0, Math.min(op.start.x, op.end.x)),
    y = Math.max(0, Math.min(op.start.y, op.end.y));
  const width = Math.max(0, Math.min(canvas.width - x, Math.abs(op.end.x - op.start.x))),
    height = Math.max(0, Math.min(canvas.height - y, Math.abs(op.end.y - op.start.y)));
  if (
    ['crop', 'resize', 'rotate', 'flip-horizontal', 'flip-vertical', 'adjust'].includes(op.kind)
  ) {
    const before = snapshot(canvas);
    try {
      if (op.kind === 'crop') {
        if (width < 1 || height < 1) return;
        canvas.width = Math.round(width);
        canvas.height = Math.round(height);
        ctx = canvas.getContext('2d')!;
        ctx.drawImage(before, x, y, width, height, 0, 0, canvas.width, canvas.height);
      }
      if (op.kind === 'resize') {
        dimensions(op.width!, op.height!);
        canvas.width = op.width!;
        canvas.height = op.height!;
        ctx = canvas.getContext('2d')!;
        ctx.imageSmoothingQuality = 'high';
        ctx.drawImage(before, 0, 0, canvas.width, canvas.height);
      }
      if (op.kind === 'rotate') {
        canvas.width = before.height;
        canvas.height = before.width;
        ctx = canvas.getContext('2d')!;
        ctx.save();
        ctx.translate(canvas.width, 0);
        ctx.rotate(Math.PI / 2);
        ctx.drawImage(before, 0, 0);
        ctx.restore();
      }
      if (op.kind.startsWith('flip-')) {
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        ctx.save();
        const horizontal = op.kind === 'flip-horizontal';
        ctx.translate(horizontal ? canvas.width : 0, horizontal ? 0 : canvas.height);
        ctx.scale(horizontal ? -1 : 1, horizontal ? 1 : -1);
        ctx.drawImage(before, 0, 0);
        ctx.restore();
      }
      if (op.kind === 'adjust') {
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        ctx.save();
        ctx.filter = `brightness(${100 + (op.brightness || 0)}%) contrast(${100 + (op.contrast || 0)}%) saturate(${100 + (op.saturation || 0)}%)`;
        ctx.drawImage(before, 0, 0);
        ctx.restore();
      }
    } finally {
      before.width = 0;
      before.height = 0;
    }
    return;
  }
  ctx.save();
  ctx.globalAlpha = op.opacity;
  ctx.strokeStyle = op.color;
  ctx.fillStyle = op.color;
  ctx.lineWidth = op.size;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  try {
    if (op.kind === 'brush') {
      const points = op.points || [op.start];
      ctx.beginPath();
      ctx.moveTo(points[0].x, points[0].y);
      for (const p of points.slice(1)) ctx.lineTo(p.x, p.y);
      ctx.stroke();
      if (points.length === 1) {
        ctx.beginPath();
        ctx.arc(points[0].x, points[0].y, op.size / 2, 0, Math.PI * 2);
        ctx.fill();
      }
    } else if (op.kind === 'rectangle') ctx.strokeRect(x, y, width, height);
    else if (op.kind === 'circle') {
      ctx.beginPath();
      ctx.ellipse(x + width / 2, y + height / 2, width / 2, height / 2, 0, 0, 2 * Math.PI);
      ctx.stroke();
    } else if (op.kind === 'redact') {
      ctx.globalAlpha = 1;
      ctx.fillStyle = '#000000';
      ctx.fillRect(Math.floor(x), Math.floor(y), Math.ceil(width), Math.ceil(height));
    } else if (op.kind === 'highlight') {
      ctx.globalAlpha = Math.min(op.opacity, 0.35);
      ctx.fillRect(x, y, width, height);
    } else if (op.kind === 'text' || op.kind === 'watermark') {
      const fontSize = op.size * 4;
      ctx.font = `600 ${fontSize}px "Inter Variable", sans-serif`;
      const lines = (op.text || '').split('\n');
      lines.forEach((line, i) => {
        const px =
          op.kind === 'watermark'
            ? Math.max(12, canvas.width - ctx.measureText(line).width - 24)
            : op.start.x;
        const py =
          op.kind === 'watermark'
            ? canvas.height - 24 - (lines.length - i - 1) * fontSize * 1.2
            : op.start.y + i * fontSize * 1.2;
        ctx.fillText(line, px, py);
      });
    } else if (op.kind === 'line' || op.kind === 'arrow') {
      ctx.beginPath();
      ctx.moveTo(op.start.x, op.start.y);
      ctx.lineTo(op.end.x, op.end.y);
      if (op.kind === 'arrow') {
        const angle = Math.atan2(op.end.y - op.start.y, op.end.x - op.start.x),
          head = op.size * 5;
        ctx.moveTo(
          op.end.x - head * Math.cos(angle - Math.PI / 6),
          op.end.y - head * Math.sin(angle - Math.PI / 6)
        );
        ctx.lineTo(op.end.x, op.end.y);
        ctx.lineTo(
          op.end.x - head * Math.cos(angle + Math.PI / 6),
          op.end.y - head * Math.sin(angle + Math.PI / 6)
        );
      }
      ctx.stroke();
    } else if ((op.kind === 'blur' || op.kind === 'pixelate') && width >= 1 && height >= 1) {
      const before = snapshot(canvas);
      ctx.globalAlpha = 1;
      try {
        if (op.kind === 'blur') {
          ctx.beginPath();
          ctx.rect(x, y, width, height);
          ctx.clip();
          ctx.clearRect(x, y, width, height);
          ctx.filter = `blur(${Math.min(40, op.size)}px)`;
          ctx.drawImage(before, 0, 0);
        } else {
          const small = document.createElement('canvas');
          small.width = Math.max(1, Math.ceil(width / op.size));
          small.height = Math.max(1, Math.ceil(height / op.size));
          small
            .getContext('2d')!
            .drawImage(before, x, y, width, height, 0, 0, small.width, small.height);
          ctx.imageSmoothingEnabled = false;
          ctx.clearRect(x, y, width, height);
          ctx.drawImage(small, 0, 0, small.width, small.height, x, y, width, height);
          small.width = 0;
          small.height = 0;
        }
      } finally {
        before.width = 0;
        before.height = 0;
      }
    }
  } finally {
    ctx.restore();
  }
}
export function render(canvas: HTMLCanvasElement, original: HTMLImageElement, edits: Edit[]) {
  canvas.width = original.naturalWidth;
  canvas.height = original.naturalHeight;
  canvas.getContext('2d')!.drawImage(original, 0, 0);
  for (const edit of edits) paint(canvas, edit);
}
