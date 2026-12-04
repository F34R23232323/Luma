import type { Page } from './types.ts';

export const workspaceSections: readonly Page[] = [
  'files', 'dashboard', 'library', 'editor', 'compressor', 'favorites', 'folders',
  'collections', 'shares', 'sharex', 'analytics', 'integrations', 'requests',
  'trash', 'settings', 'admin'
];

export function workspacePage(pathname: string): Page {
  const section = pathname.match(/^\/workspace\/([^/]+)\/?$/)?.[1];
  return workspaceSections.find((key) => key === section) || 'library';
}
