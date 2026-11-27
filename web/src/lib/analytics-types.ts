export type Metric =
  | 'requests'
  | 'viewer_visits'
  | 'unique_viewer_days'
  | 'downloads'
  | 'bandwidth'
  | 'automated_requests'
  | 'thumbnails'
  | 'conditional_requests'
  | 'cache_hits'
  | 'cache_misses'
  | 'transforms'
  | 'average_ms';
export type Metrics = Record<Metric, number>;
export type Breakdown = {
  name: string;
  count: number;
  size?: number;
  bandwidth?: number;
  id?: string | null;
};
export type ReportImage = {
  id: string;
  title: string;
  extension: string | null;
  owner_id: string;
  created_at?: string;
  requests?: number;
  visits?: number;
  bandwidth?: number;
};
export type Report = {
  storage_history: { date: string; bytes: number; images: number; sampled_at: string }[];
  downloads: { image_id: string; title: string; bytes: number; created_at: string }[];
  most_viewed: ReportImage[];
  current: Metrics;
  previous: Metrics;
  history: (Metrics & { at: string })[];
  uploads: { at: string; uploads: number; bytes: number }[];
  inventory: Record<
    | 'images'
    | 'trash'
    | 'storage'
    | 'quota'
    | 'today'
    | 'week'
    | 'month'
    | 'folders'
    | 'collections',
    number
  > &
    Record<'all_time_requests' | 'all_time_downloads', number>;
  formats: Breakdown[];
  folder_storage: Breakdown[];
  sources: Breakdown[];
  recent: ReportImage[];
  popular: ReportImage[];
  shares: {
    id: string;
    image_id: string;
    title: string;
    extension: string;
    alias: string;
    created_at: string;
    revoked: boolean;
    owner_id: string;
  }[];
  active_folders: { id: string | null; name: string; requests: number; bandwidth: number }[];
  activity: { kind: string; detail: string; image_id: string | null; created_at: string }[];
  distributions: Record<string, Breakdown[]>;
  collection: {
    enabled: boolean;
    referrers: boolean;
    geography: boolean;
    country_database: boolean;
    anonymized: boolean;
    retention_days: number;
    trusted_proxy_ranges: number;
  };
  first_recorded_at: string | null;
  period: { start: string; end: string; previous_start: string; days: number; bucket: string };
  scope: {
    owner: string | null;
    folder: string | null;
    image: string | null;
    country: string | null;
    global: boolean;
    exclude_bots: boolean;
  };
  can_global: boolean;
};
export function change(current: number, previous: number): string {
  return previous
    ? `${current >= previous ? '+' : ''}${Math.round(((current - previous) / previous) * 100)}% vs previous period`
    : current
      ? 'No activity in previous period'
      : 'No change';
}
