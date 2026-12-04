export interface WorkspaceFile {
  id: string;
  filename: string;
  mime: string;
  kind: 'code' | 'document' | 'audio' | 'video' | 'archive';
  size: number;
  created_at: string;
  shared: boolean;
  share_expires_at: string | null;
}
export function fileContent(id: string, token = '', download = false) {
  const q = new URLSearchParams();
  if (token) q.set('token', token);
  if (download) q.set('download', 'true');
  return `/api/v1/files/${encodeURIComponent(id)}/content?${q}`;
}
