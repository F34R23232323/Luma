// Public, synthetic documentation fixtures. Never use these in production.
export const at = '2026-11-27T10:00:00Z';
export const brand = {
  name: 'Luma',
  accent: '#b7a1ff',
  background: null,
  description: 'A little space for your images.',
  login_heading: 'Your images.\nA place to belong.',
  login_subtitle: 'A thoughtful home for the things you create.',
  footer: 'Made for the way you create.',
  support_url: '',
  terms_url: '',
  privacy_url: '',
  social_links: [],
  default_theme: 'midnight',
  logo: null,
  favicon: null,
  font: null
};
export const images = [
  'Violet horizon',
  'Quiet geometry',
  'After the rain',
  'Golden interval',
  'Blue hour',
  'Soft focus',
  'A little warmth',
  'Into the green',
  'First light'
].map((title, i) => ({
  id: `demo${String(i + 1).padStart(20, '0')}`,
  custom_slug: null,
  title,
  filename: `study-${i + 1}.png`,
  description: 'An original geometric study from the Luma documentation demo.',
  extension: 'png',
  mime: 'image/png',
  size: 420000 + i * 87000,
  width: 1200,
  height: i % 3 === 1 ? 1200 : 800,
  folder_id: i % 2 ? 'captures' : i % 4 === 2 ? 'folder' : null,
  visibility: i % 3 === 0 ? 'public' : 'private',
  favorite: i < 3,
  tags: ['design', i % 2 ? 'geometry' : 'landscape'],
  source: i % 2 ? 'ShareX' : 'Web',
  frames: 1,
  sha256: '0'.repeat(64),
  original_filename: `study-${i + 1}.png`,
  rating: i < 3 ? 5 : 0,
  pinned: i === 0,
  palette: ['#b7a1ff', '#605297', '#202138'],
  metadata: {},
  views: 120 + i * 43,
  downloads: 12 + i * 5,
  created_at: at,
  updated_at: at,
  deleted_at: null,
  expires_at: null,
  author: 'Alex Demo',
  allow_download: true,
  allow_transform: true
}));
export const user = {
  id: 'owner',
  name: 'Alex Demo',
  email: 'alex@example.test',
  username: 'alex',
  role: 'admin',
  quota: 10737418240,
  storage: 8900000,
  images: 9,
  settings: { motion: false },
  permissions: ['*'],
  approved: true,
  email_verified: true,
  disabled: false,
  created_at: at,
  avatar_image: null
};
export const folders = [
  {
    id: 'folder',
    name: 'Design studies',
    description: 'Small ideas, carefully collected.',
    parent_id: null,
    count: images.filter((image) => image.folder_id === 'folder').length,
    size: images
      .filter((image) => image.folder_id === 'folder')
      .reduce((sum, image) => sum + image.size, 0),
    color: '#b7a1ff',
    icon: 'folder',
    pinned: true,
    cover_image: images[2].id,
    created_at: at
  },
  {
    id: 'captures',
    name: 'Screenshots',
    description: 'From capture to collection.',
    parent_id: null,
    count: images.filter((image) => image.folder_id === 'captures').length,
    size: images
      .filter((image) => image.folder_id === 'captures')
      .reduce((sum, image) => sum + image.size, 0),
    color: '#8dd9be',
    icon: 'folder',
    pinned: false,
    created_at: at
  }
];
export const collections = [
  {
    id: 'collection',
    name: 'Color & form',
    description: 'A palette for the next idea.',
    count: 9,
    size: 8900000,
    cover_image: images[1].id,
    color: '#b7a1ff',
    icon: 'collections',
    pinned: true,
    smart: false,
    rules: {},
    created_at: at
  }
];
const metrics = {
  requests: 1842,
  viewer_visits: 624,
  unique_viewer_days: 318,
  downloads: 127,
  bandwidth: 870000000,
  automated_requests: 82,
  thumbnails: 342,
  conditional_requests: 42,
  cache_hits: 963,
  cache_misses: 147,
  transforms: 96,
  average_ms: 14
};
const inventory = {
  images: 9,
  trash: 0,
  storage: 8900000,
  quota: user.quota,
  today: 3,
  week: 9,
  month: 9,
  folders: 2,
  collections: 1,
  all_time_requests: 1842,
  all_time_downloads: 127
};
const defaults = {
  visibility: 'private',
  format: 'original',
  quality: 85,
  filename_pattern: '{name}',
  duplicates: 'reuse',
  retain_metadata: false,
  folder_id: null,
  collection_id: null,
  tags: [],
  expires_hours: null
};
const policy = {
  default_uploads: defaults,
  registration: 'invitation',
  email_verification: false,
  username_login: true,
  trash_days: 30,
  max_folder_depth: 8,
  announcements: [],
  maintenance: false,
  comments: true,
  explore: true,
  guest_uploads: true,
  upload_requests: true,
  guest_owner: 'owner',
  guest_max_bytes: 5242880,
  guest_daily_limit: 20,
  ocr: false,
  perceptual_hashing: true,
  analytics: true,
  analytics_geo: false,
  analytics_referrers: true,
  max_upload_bytes: 20971520,
  uploads_per_minute: 30,
  api_requests_per_minute: 120,
  daily_upload_limit: 0,
  monthly_bandwidth_limit: 0
};
export const profiles = [
  {
    id: 'profile',
    name: 'Desktop captures',
    folder_id: 'captures',
    collection_id: null,
    visibility: 'unlisted',
    tags: ['capture'],
    date_routing: 'month',
    expires_hours: null,
    max_size: 20971520,
    revoked_at: null,
    last_used_at: at,
    upload_count: 128,
    created_at: at,
    options: {
      ...defaults,
      rules: [{ kind: 'filename', pattern: 'design-*', key: '', folder_id: 'folder', subpath: '' }]
    }
  }
];
/** @param {string} path */
export function responseFor(path, query = new URLSearchParams(), mode = 'workspace') {
  if (path === '/domain-host') return { kind: 'application' };
  if (path === '/branding') return brand;
  if (path === '/auth/status')
    return {
      initialized: mode !== 'setup',
      name: 'Luma',
      accent: brand.accent,
      max_upload_size: 20971520,
      announcements: [],
      registration: 'public',
      email_available: true,
      oidc_available: true,
      explore: true,
      guest_uploads: true,
      upload_requests: true
    };
  if (path === '/auth/me') return user;
  if (path === '/folders') return folders;
  if (path === '/collections') return collections;
  if (path === '/stats')
    return {
      summary: { ...inventory, favorites: 3, requests: 1842, downloads: 127 },
      quota: user.quota,
      bandwidth: 870000000,
      history: [],
      formats: [],
      sources: [],
      activity: []
    };
  if (path === '/images') {
    let list =
      query.get('trash') === 'true'
        ? []
        : query.get('favorite') === 'true'
          ? images.slice(0, 3)
          : images;
    if (query.get('unfiled') === 'true') list = list.filter((image) => !image.folder_id);
    if (query.get('folder')) list = list.filter((image) => image.folder_id === query.get('folder'));
    return { images: list, total: list.length };
  }
  if (path === '/analytics')
    return {
      current: metrics,
      previous: Object.fromEntries(
        Object.entries(metrics).map(([k, v]) => [k, Math.round(v * 0.64)])
      ),
      inventory,
      history: Array.from({ length: 30 }, (_, i) => ({
        ...metrics,
        at: `2026-11-${String(i + 1).padStart(2, '0')}T00:00:00Z`,
        requests: 20 + i * 3 + (i % 5) * 12,
        bandwidth: 1000000 * (i + 1),
        downloads: i % 9,
        viewer_visits: 10 + i,
        unique_viewer_days: 5 + i,
        transforms: 3 + (i % 5)
      })),
      uploads: [],
      storage_history: [],
      downloads: [],
      most_viewed: [],
      formats: [],
      folder_storage: [],
      sources: [],
      recent: images.slice(0, 4),
      popular: images.slice(0, 4),
      shares: [],
      active_folders: [],
      activity: [],
      distributions: {},
      collection: { enabled: true, geography: false, country_database: false, retention_days: 90 },
      first_recorded_at: at,
      period: {
        start: '2026-11-01T00:00:00Z',
        end: '2026-12-01T00:00:00Z',
        days: 30,
        bucket: 'day'
      },
      scope: {},
      can_global: true
    };
  if (path === '/profiles') return profiles;
  if (path === '/notifications')
    return {
      notifications: [
        {
          id: 1,
          kind: 'upload',
          title: 'Your images are ready',
          body: 'Three new design studies have joined your library.',
          image_id: null,
          read_at: null,
          created_at: at
        }
      ],
      unread: 1
    };
  if (path === '/health') return { status: 'ok' };
  if (path === '/shares')
    return [
      {
        id: 'share',
        image_id: images[0].id,
        title: images[0].title,
        label: 'Design review',
        password_protected: true,
        allowed_users: [],
        created_at: at,
        expires_at: null,
        revoked_at: null,
        views: 24,
        downloads: 8,
        max_views: 100,
        max_downloads: 20,
        alias: 'design-review'
      }
    ];
  if (path === '/albums') return [];
  if (path === '/requests')
    return [
      {
        id: 'request',
        title: 'Team moodboard',
        description: 'Drop your inspiration for the next project.',
        folder_id: 'folder',
        max_files: 50,
        max_file_bytes: 5242880,
        max_total_bytes: 104857600,
        received_files: 9,
        received_bytes: 8900000,
        expires_at: '2027-01-01T00:00:00Z',
        revoked_at: null
      }
    ];
  if (path === '/webhooks')
    return {
      webhooks: [
        {
          id: 'hook',
          name: 'Creative workflow',
          hostname: 'hooks.example.test',
          kind: 'generic',
          events: ['upload', 'share.created'],
          profile_id: null,
          enabled: true,
          pending: 0,
          failed: 0,
          dropped: 0
        }
      ],
      events: ['upload', 'delete', 'share.created', 'share.expired', 'quota.warning', 'moderation']
    };
  if (path === '/uploads/defaults') return defaults;
  if (path === '/auth/sessions')
    return [
      {
        id: 'session',
        current: true,
        label: 'Demo browser',
        trusted: true,
        last_used_at: at,
        created_at: at,
        expires_at: '2027-01-01T00:00:00Z'
      }
    ];
  if (path === '/auth/mfa') return { enabled: true, recovery_codes_remaining: 8 };
  if (path === '/auth/passkeys')
    return [{ id: 'passkey', name: 'Personal security key', created_at: at, last_used_at: at }];
  if (path === '/account/tokens')
    return { tokens: [], scopes: ['images:read', 'upload', 'share', 'account:read'] };
  if (path === '/account/profile')
    return {
      name: user.name,
      username: 'alex',
      bio: 'Collecting small moments of inspiration.',
      avatar_image: null
    };
  if (path === '/auth/oidc') return { configured: true, linked: false };
  if (path === '/admin')
    return {
      users: [user],
      jobs: [
        { status: 'done', count: 128 },
        { status: 'pending', count: 0 }
      ],
      failed: [],
      version: '0.1.0',
      can_manage_users: true,
      can_manage_jobs: true
    };
  if (path === '/admin/roles')
    return {
      roles: [
        { name: 'admin', permissions: ['*'], builtin: true, users: 1 },
        { name: 'user', permissions: ['library', 'upload', 'share'], builtin: true, users: 0 }
      ],
      permissions: ['library', 'upload', 'share', 'moderate', 'admin:users', 'admin:settings']
    };
  if (path === '/admin/policy') return { policy, mail_available: true };
  if (path === '/admin/branding') return { branding: brand, source: 'database', locked_fields: [] };
  if (path === '/admin/domains')
    return {
      application_url: 'https://images.example.test',
      domains: [
        {
          id: 'domain',
          hostname: 'media.example.test',
          kind: 'image',
          path_prefix: '/i/',
          challenge: 'demo-only',
          verified_at: at,
          checked_at: at,
          healthy: true,
          health_error: null
        }
      ]
    };
  if (path === '/admin/system')
    return {
      database: true,
      redis: true,
      storage: true,
      provider: 'local',
      cache_files: 28,
      cache_bytes: 3200000,
      max_upload_bytes: 20971520,
      analytics_dropped: 0,
      totals: { accounts: 1, images: 9, storage: 8900000, bandwidth_month: 870000000 },
      processing: { cache_bytes: 536870912, cache_days: 7, concurrency: 2, timeout_seconds: 20 }
    };
  if (path === '/admin/images')
    return {
      images: images.map((i) => ({ ...i, owner: 'Alex Demo', blocked: false })),
      more: false
    };
  if (path === '/admin/jobs')
    return {
      jobs: [
        {
          id: 1,
          image_id: images[0].id,
          kind: 'thumbnail',
          status: 'done',
          attempts: 1,
          error: null,
          created_at: at
        }
      ],
      workers: [{ id: 'demo-worker', seen_at: at, job_id: null, healthy: true }]
    };
  if (path === '/admin/logs')
    return {
      audit: [
        {
          id: 1,
          actor_id: 'owner',
          detail: 'Demo upload completed',
          image_id: images[0].id,
          created_at: at
        }
      ],
      application: [
        {
          id: 1,
          component: 'worker',
          level: 'info',
          message: 'Thumbnail job completed',
          job_id: 1,
          created_at: at
        }
      ]
    };
  if (path === '/public/explore') return { images };
  if (path === '/public/guest' || path.startsWith('/public/requests/'))
    return {
      title: 'Team moodboard',
      description: 'A shared starting point for our next idea.',
      max_file_bytes: 5242880,
      max_files: 50,
      received_files: 9,
      received_bytes: 8900000,
      max_total_bytes: 104857600,
      expires_at: '2027-01-01T00:00:00Z',
      expires_hours: 24
    };
  if (path.startsWith('/public/albums/'))
    return {
      locked: query.get('locked') === 'true',
      album: {
        title: 'Color & form',
        description: 'A collection of original geometric studies.',
        alias: 'color-and-form',
        cover_image: images[0].id
      },
      images,
      page: 0,
      has_more: false
    };
  if (path.startsWith('/public/demo')) return images.find((i) => path.endsWith(i.id)) || images[0];
  if (path.endsWith('/comments')) return { available: true, comments: [] };
  if (path.endsWith('/versions'))
    return [
      {
        id: 'version',
        label: 'Soft violet edit',
        filename: 'violet-edit.png',
        extension: 'png',
        size: 450000,
        width: 1200,
        height: 800,
        created_at: at
      }
    ];
  if (path.startsWith('/images/')) return images.find((i) => path.endsWith(i.id)) || images[0];
  if (path === '/auth/setup/check')
    return {
      checks: { database: true, redis: true, storage: true, ready: true },
      public_url: 'http://127.0.0.1:5175',
      storage_provider: 'local',
      max_upload_bytes: 20971520,
      mail_available: false,
      secure: false,
      branding: brand,
      branding_source: 'database',
      locked_fields: []
    };
  if (
    [
      '/domains',
      '/tags',
      '/searches',
      '/folders/shared',
      '/saved-searches',
      '/uploads',
      '/admin/branding/assets',
      '/admin/invitations',
      '/admin/reports',
      '/admin/tokens',
      '/account/history'
    ].includes(path)
  )
    return [];
  if (path === '/files') return { files: [], more: false };
  return undefined;
}

// Original vector studies: no network downloads, third-party photos or personal media.
export function artwork(index = 0) {
  const palettes = [
    ['#211b38', '#8265bd', '#e9c7fc'],
    ['#182d3a', '#55a9b2', '#d9ece1'],
    ['#382633', '#b77484', '#f4d6b8'],
    ['#30271f', '#bc8e53', '#f8dfa0'],
    ['#131d36', '#567bc1', '#a9ccf4'],
    ['#25223a', '#8078b9', '#e2d5f2'],
    ['#402e29', '#cd8d69', '#f9dcb4'],
    ['#182e2a', '#609879', '#cce2b2'],
    ['#24233c', '#9b83bb', '#f0c6c2']
  ];
  const [dark, mid, light] = palettes[index % palettes.length];
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="800" viewBox="0 0 1200 800"><defs><linearGradient id="sky" x2="0" y2="1"><stop stop-color="${dark}"/><stop offset="1" stop-color="${mid}"/></linearGradient></defs><rect width="1200" height="800" fill="url(#sky)"/><circle cx="${780 - index * 25}" cy="270" r="125" fill="${light}"/><path d="M0 600L280 300 540 560 850 380 1200 600V800H0Z" fill="${mid}"/><path d="M0 700L340 480 700 720 1000 500 1200 650V800H0Z" fill="${dark}"/><path d="M0 757Q300 650 600 757T1200 757V800H0Z" fill="${light}" opacity=".14"/></svg>`;
}
