/** Leave ordinary text paste and editable fields under the browser's control. */
export function pastedImages(event: ClipboardEvent): File[] {
  if (event.defaultPrevented) return [];
  const target = event.target;
  if (
    target instanceof HTMLElement &&
    (target.closest('input, textarea, select') || target.isContentEditable)
  )
    return [];
  return Array.from(event.clipboardData?.files || []).filter((file) =>
    file.type.startsWith('image/')
  );
}

export async function readClipboardImages(): Promise<File[]> {
  const fallback = 'Use Ctrl+V (⌘V on Mac) to paste an image here.';
  if (!navigator.clipboard?.read) throw new Error(`Clipboard access is unavailable. ${fallback}`);
  try {
    const items = await navigator.clipboard.read();
    const files: File[] = [];
    for (const item of items) {
      const type = item.types.find((type) => type.startsWith('image/'));
      if (!type) continue;
      const blob = await item.getType(type);
      const extension = type.split('/')[1].replace(/[^a-z0-9]/gi, '') || 'png';
      files.push(
        new File([blob], `clipboard-${Date.now()}-${files.length + 1}.${extension}`, { type })
      );
    }
    if (!files.length) throw new Error('Copy an image first, then paste it here.');
    return files;
  } catch (error) {
    if (error instanceof DOMException) throw new Error(`Clipboard access was blocked. ${fallback}`);
    throw error;
  }
}
