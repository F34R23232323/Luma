<script lang="ts">
  import './workspace.css';
  import { customSelect } from '#lib/custom-select.ts';
  import { workspacePage } from '#lib/workspace-routes.ts';
  import { goto } from '$app/navigation';
  import { page as route } from '$app/state';
  import { onMount, tick, type Snippet } from 'svelte';
  import { fly, motionLevel } from '#lib/motion.ts';
  import Icon from '#lib/Icon.svelte';
  import Avatar from '#lib/Avatar.svelte';
  import LibraryControls, { type Filters } from '#lib/LibraryControls.svelte';
  import Modal from '#lib/Modal.svelte';
  import Auth from '#lib/Auth.svelte';
  import Setup from '#lib/Setup.svelte';
  import BulkTools from '#lib/BulkTools.svelte';
  import StatusPage from '#lib/StatusPage.svelte';
  import Upload from '#lib/Upload.svelte';
  import { pastedImages } from '#lib/clipboard.ts';
  import ImageStudio from '#lib/ImageStudio.svelte';
  import Files from '#lib/Files.svelte';
  import MediaLibrary from '#lib/MediaLibrary.svelte';
  import VideoStudio from '#lib/VideoStudio.svelte';
  import type { WorkspaceFile } from '#lib/files.ts';
  import Compressor from '#lib/Compressor.svelte';
  import Viewer from '#lib/Viewer.svelte';
  import Profiles from '#lib/Profiles.svelte';
  import Dashboard from '#lib/Dashboard.svelte';
  import Account from '#lib/Account.svelte';
  import Spaces from '#lib/Spaces.svelte';
  import AlbumLinks from '#lib/AlbumLinks.svelte';
  import Admin from '#lib/Admin.svelte';
  import Integrations from '#lib/Integrations.svelte';
  import Notifications from '#lib/Notifications.svelte';
  import UploadRequests from '#lib/UploadRequests.svelte';
  import Appearance from '#lib/Appearance.svelte';
  import Brand from '#lib/Brand.svelte';
  import { branding, defaultBranding, type Branding as BrandConfig } from '#lib/branding.ts';
  import { validTheme, bounded } from '#lib/themes.ts';
  import {
    api,
    copy,
    bytes,
    date,
    relative,
    thumb,
    direct,
    refreshImageSlug,
    type User,
    type Media,
    type Folder,
    type Collection,
    type Stats,
    type Page,
    type Share
  } from '#lib/types.ts';
  let { children }: { children: Snippet } = $props();
  let appName = $derived($branding.name);
  let maxUploadMB = $state(20);
  let filesRevision = $state(0);
  let mediaCount = $state(0);
  let editorMode = $state<'image' | 'video'>('image');
  let videoSource = $state<WorkspaceFile | null>(null);
  let capturedFrame = $state.raw<File | null>(null);
  let linkRequest: WorkspaceFile | null = null;
  async function editVideo(file: WorkspaceFile, shareGif = false) {
    await goto('/workspace/editor');
    editorMode = 'video';
    videoSource = { ...file };
    linkRequest = shareGif ? videoSource : null;
  }
  function takeLinkRequest(file: WorkspaceFile) {
    if (linkRequest !== file) return false;
    linkRequest = null;
    return true;
  }
  let user = $state<User | null>(null);
  let initialized = $state(true);
  let authOptions = $state({
    registration: 'disabled',
    email_available: false,
    oidc_available: false,
    explore: false,
    guest_uploads: false,
    upload_requests: true
  });
  let bulkOpen = $state(false);
  let bulkSession = $state(0);
  let transitionImage = $state('');
  let booting = $state(true);
  let bootError = $state('');
  const pageUrl = (next: Page, f = '', c = '') => {
    const url = new URL(next === 'library' && !f && !c ? '/' : `/workspace/${next}`, route.url.origin);
    if (f) url.searchParams.set('folder', f);
    if (c) url.searchParams.set('collection', c);
    return `${url.pathname}${url.search}`;
  };
  let page = $state<Page>(workspacePage(route.url.pathname));
  const pageTitle = $derived({
    dashboard: 'Dashboard', library: 'Media library', editor: 'Image editor',
    files: 'Files & Code', compressor: 'Compressor', favorites: 'Favorites', folders: 'Folders',
    collections: 'Collections', shares: 'Shared links', sharex: 'ShareX',
    analytics: 'Analytics', integrations: 'Integrations', requests: 'Upload requests',
    trash: 'Trash', settings: 'Settings', admin: 'Administration'
  }[page]);
  let navigationTick = $state(0);
  let navigating = $state(false);
  let galleryImages = $state<Media[]>([]);
  let galleryTotal = $state(0);
  let resultKey = $state('');
  let folders = $state<Folder[]>([]);
  let collections = $state<Collection[]>([]);
  let stats = $state<Stats | null>(null);
  let shares = $state<Share[]>([]);
  let fetching = $state(false);
  let search = $state('');
  let searchInput = $state<HTMLInputElement>();
  let folder = $state(route.url.searchParams.get('folder') || '');
  let collection = $state(route.url.searchParams.get('collection') || '');
  let sort = $state('newest');
  let fileFormat = $state('');
  let visibility = $state('');
  let source = $state('');
  let layout = $state('masonry');
  let filters = $state(false);
  const emptyAdvanced = (): Filters => ({
    tag: '',
    pinned: false,
    duplicates: false,
    rating: null,
    min_size: null,
    max_size: null,
    min_width: null,
    max_width: null,
    min_height: null,
    max_height: null,
    after: '',
    before: '',
    color: '',
    similar: ''
  });
  let advanced = $state<Filters>(emptyAdvanced());
  let thumbnailSize = $state(260);
  let recentSearches = $state<string[]>([]);
  let suggestions = $state(false);
  let suggestionIndex = $state(-1);
  const currentQuery = $derived({
    q: search,
    sort,
    format: fileFormat,
    visibility,
    source,
    folder: folder || null,
    unfiled: page === 'library' && !folder && !collection,
    collection: collection || null,
    favorite: page === 'favorites',
    trash: page === 'trash',
    ...advanced,
    similar: advanced.similar || null
  });
  const hasAdvanced = $derived(
    Object.values(advanced).some((v) => v !== '' && v !== null && v !== false)
  );
  function applyView(q: Record<string, unknown>, mode: string) {
    search = String(q.q || '');
    sort = String(q.sort || 'newest');
    fileFormat = String(q.format || '');
    visibility = String(q.visibility || '');
    source = String(q.source || '');
    folder = String(q.folder || '');
    collection = String(q.collection || '');
    page = q.trash ? 'trash' : q.favorite ? 'favorites' : 'library';
    void goto(pageUrl(page, String(q.folder || ''), String(q.collection || '')));
    layout = mode;
    const blank = emptyAdvanced();
    for (const key of Object.keys(blank) as (keyof Filters)[]) {
      if (q[key] !== undefined && q[key] !== null) Object.assign(blank, { [key]: q[key] });
    }
    advanced = blank;
    pageNumber = 0;
  }
  async function rememberSearch(value: string) {
    search = value;
    suggestions = false;
    if (!user || !value.trim()) return;
    recentSearches = [value, ...recentSearches.filter((s) => s !== value)].slice(0, 10);
    try {
      user.settings = await api('/settings', 'PATCH', { recent_searches: recentSearches });
    } catch (e) {
      toast((e as Error).message);
    }
  }
  let pageNumber = $state(0);
  const galleryQuery = $derived.by(() => {
    const q = new URLSearchParams({ page: String(pageNumber), limit: '60' });
    for (const [key, value] of Object.entries(currentQuery)) {
      if (value !== '' && value !== null && value !== false) q.set(key, String(value));
    }
    return q.toString();
  });
  const isGallery = $derived(['library', 'favorites', 'trash'].includes(page));
  const galleryKey = $derived(isGallery && user ? `${user.id}:${galleryQuery}` : '');
  // Only expose results belonging to the active view, including during the debounce.
  const images = $derived(resultKey === galleryKey ? galleryImages : []);
  const total = $derived(resultKey === galleryKey ? galleryTotal : 0);
  const loading = $derived(fetching || resultKey !== galleryKey);
  const searchSuggestions = $derived(
    [...new Set([...recentSearches, ...images.flatMap((i) => i.tags)])]
      .filter((s) => s.toLowerCase().includes(search.toLowerCase()) && s !== search)
      .slice(0, 6)
  );
  let selected = $state<string[]>([]);
  let lastSelected = 0;
  let mobileNav = $state(false);
  let view = $state<Media | null>(null);
  let slideshow = $state(false);
  let slideshowSeconds = $state(5);
  let viewerFullscreen = $state(false);
  $effect(() => {
    if (!view) {
      slideshow = false;
      viewerFullscreen = false;
    }
  });
  let uploading = $state(false);
  let uploadFiles = $state<File[]>([]);
  let dropActive = $state(false);
  let dragDepth = 0;
  let toasts = $state<{ id: number; text: string }[]>([]);
  let modal = $state<
    | ''
    | 'folder'
    | 'collection'
    | 'move'
    | 'tag'
    | 'delete'
    | 'purge'
    | 'shortcuts'
    | 'command'
    | 'rename'
  >('');
  let formName = $state('');
  let formColor = $state('#b7a1ff');
  let destination = $state('');
  let formError = $state('');
  let busy = $state(false);
  let deleteTargets = $state<Media[]>([]);
  let commandSearch = $state('');
  let context = $state<{ image: Media; x: number; y: number } | null>(null);
  let settingsTab = $state('appearance');
  let theme = $state('midnight');
  let motion = $state(true);
  let density = $state('comfortable');
  let accent = $state('#b7a1ff');
  let gallerySpacing = $state(22);
  let motionIntensity = $state('full');
  let transparency = $state(12);
  let backgroundEffects = $state(true);
  let systemLight = $state(false);
  let admin = $state<{
    users: {
      id: string;
      name: string;
      email: string;
      role: string;
      quota: number;
      storage: number;
      images: number;
    }[];
    jobs: { status: string; count: number }[];
    failed: { id: number; kind: string; attempts: number; error: string }[];
    version: string;
  } | null>(null);
  let health = $state(false);
  let collectionPicker = $state(false);
  const nav = [
    ['dashboard', 'dashboard', 'Dashboard'],
    ['library', 'grid', 'Media library'],
    ['editor', 'blur', 'Image editor'],
    ['compressor', 'minimize', 'Compressor'],
    ['files', 'folder', 'Files & Code'],
    ['favorites', 'star', 'Favorites'],
    ['folders', 'folder', 'Folders'],
    ['collections', 'collections', 'Collections'],
    ['shares', 'link', 'Shared links']
  ] as const;
  const can = (permission: string) =>
    !!user?.permissions.some((p) => p === '*' || p === permission);
  const allowedPage = (key: string) =>
    key === 'settings' ||
    (key === 'admin'
      ? !!user?.permissions.some((p) => p === '*' || p.startsWith('admin:'))
      : can(
          key === 'sharex' ? 'upload' : ['shares', 'requests'].includes(key) ? 'share' : 'library'
        ));
  const folderObject = $derived(folders.find((f) => f.id === folder));
  const collectionObject = $derived(collections.find((c) => c.id === collection));
  const heading = $derived(
    page === 'favorites'
      ? 'A few favorites.'
      : page === 'trash'
        ? 'A second chance.'
        : folderObject?.name || collectionObject?.name || 'Your creative space.'
  );
  const tagList = $derived([...new Set(images.flatMap((i) => i.tags))].slice(0, 5));
  function toast(text: string) {
    const id = Date.now() + Math.random();
    toasts = [...toasts.slice(-1), { id, text }];
    setTimeout(() => (toasts = toasts.filter((t) => t.id !== id)), 4200);
  }
  async function boot() {
    booting = true;
    bootError = '';
    try {
      const status = await api<{
        initialized: boolean;
        branding?: BrandConfig;
        name: string;
        accent: string;
        max_upload_size: number;
        registration: string;
        email_available: boolean;
        oidc_available: boolean;
        explore: boolean;
        guest_uploads: boolean;
        upload_requests: boolean;
      }>('/auth/status');
      initialized = status.initialized;
      authOptions = status;
      branding.set(
        status.branding || { ...defaultBranding, name: status.name, accent: status.accent }
      );
      theme = validTheme(status.branding?.default_theme);
      accent = status.accent;
      maxUploadMB = Math.round(status.max_upload_size / 1024 ** 2);
      if (initialized) {
        try {
          user = await api<User>('/auth/me');
          theme = validTheme(user.settings.theme || status.branding?.default_theme || 'midnight');
          gallerySpacing = bounded(user.settings.gallery_spacing, 8, 32, 22);
          motionIntensity = user.settings.motion_intensity === 'subtle' ? 'subtle' : 'full';
          transparency = bounded(user.settings.transparency, 0, 40, 12);
          backgroundEffects = user.settings.background_effects !== false;
          motion = user.settings.motion !== false;
          density = String(user.settings.density || 'comfortable');
          accent = String(user.settings.accent || status.accent);
          layout = String(user.settings.layout || 'masonry');
          thumbnailSize = Number(user.settings.thumbnail_size || 260);
          recentSearches = Array.isArray(user.settings.recent_searches)
            ? user.settings.recent_searches.map(String)
            : [];
          await refresh();
          await loadSectionData(page);
        } catch (e) {
          if ((e as Error).message !== 'Please sign in to continue.')
            bootError = (e as Error).message;
        }
      }
    } catch (e) {
      bootError = (e as Error).message;
    } finally {
      booting = false;
    }
  }
  async function refresh() {
    if (!user) return;
    filesRevision++;
    if (!can('library')) {
      folders = [];
      collections = [];
      stats = null;
      galleryImages = [];
      galleryTotal = 0;
      resultKey = '';
      if (!allowedPage(page)) {
        page = 'settings';
        void goto(pageUrl('settings'), { replaceState: true });
      }
      return;
    }
    const [f, c, s] = await Promise.all([
      api<Folder[]>('/folders'),
      api<Collection[]>('/collections'),
      api<Stats>('/stats')
    ]);
    folders = f;
    collections = c;
    stats = s;
    if (page === 'shares') shares = await api<Share[]>('/shares');
    await loadGallery();
  }
  let request = 0;
  async function loadGallery() {
    if (!user || !can('library') || !isGallery) return;
    const current = ++request;
    const key = galleryKey;
    fetching = true;
    try {
      const r = await api<{ images: Media[]; total: number }>(`/images?${galleryQuery}`);
      if (current === request && key === galleryKey) {
        galleryImages = r.images;
        galleryTotal = r.total;
        resultKey = key;
      }
    } catch (e) {
      if (current === request && key === galleryKey) {
        if (resultKey !== key) {
          galleryImages = [];
          galleryTotal = 0;
          resultKey = key;
        }
        toast((e as Error).message);
      }
    } finally {
      if (current === request) fetching = false;
    }
  }
  onMount(() => {
    boot();
    const query = matchMedia('(prefers-color-scheme: light)');
    const changed = () => {
      systemLight = query.matches;
    };
    changed();
    query.addEventListener('change', changed);
    return () => query.removeEventListener('change', changed);
  });
  $effect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.dataset.personalAccent = String(!!user?.settings.accent);
      document.documentElement.dataset.theme =
        theme === 'system' ? (systemLight ? 'light' : 'midnight') : theme;
      document.documentElement.dataset.effects = backgroundEffects ? 'on' : 'off';
      document.documentElement.style.setProperty('--gallery-gap', `${gallerySpacing}px`);
      document.documentElement.style.setProperty('--glass-opacity', `${100 - transparency}%`);
      document.documentElement.style.setProperty(
        '--motion-time',
        motionIntensity === 'subtle' ? '0.15s' : '0.35s'
      );
      document.documentElement.dataset.motion = motion ? motionIntensity : 'off';
      document.documentElement.dataset.density = density;
      document.documentElement.style.setProperty(
        '--accent',
        /^#[0-9a-fA-F]{6}$/.test(accent) ? accent : '#b7a1ff'
      );
    }
  });
  $effect(() => {
    const key = galleryKey;
    selected = [];
    if (key) {
      const timer = setTimeout(() => {
        loadGallery();
      }, 250);
      return () => {
        clearTimeout(timer);
        ++request;
        fetching = false;
      };
    }
  });
  $effect(() => {
    void [
      search,
      sort,
      fileFormat,
      visibility,
      source,
      folder,
      collection,
      JSON.stringify(advanced)
    ];
    pageNumber = 0;
  });
  let lastRoute = `${route.url.pathname}${route.url.search}`;
  $effect(() => {
    const current = `${route.url.pathname}${route.url.search}`;
    if (current === lastRoute) return;
    lastRoute = current;
    const next = workspacePage(route.url.pathname);
    const nextFolder = route.url.searchParams.get('folder') || '';
    const nextCollection = route.url.searchParams.get('collection') || '';
    if (page === next && folder === nextFolder && collection === nextCollection) return;
    navigationTick++;
    page = allowedPage(next) ? next : 'settings';
    folder = nextFolder;
    collection = nextCollection;
    search = '';
    advanced = emptyAdvanced();
    fileFormat = '';
    visibility = '';
    source = '';
    selected = [];
    mobileNav = false;
    context = null;
    void loadSectionData(page);
  });
  async function loadSectionData(next: Page) {
    if (next === 'shares') shares = await api<Share[]>('/shares');
    if (next === 'admin') {
      try {
        [admin, health] = await Promise.all([
          api<typeof admin>('/admin'),
          api('/health').then(() => true)
        ]);
      } catch (e) {
        toast((e as Error).message);
      }
    }
  }
  async function go(next: Page, f = '', c = '') {
    if (!allowedPage(next)) next = 'settings';
    const destination = pageUrl(next, f, c);
    const changed = `${route.url.pathname}${route.url.search}` !== destination;
    page = next;
    folder = f;
    collection = c;
    search = '';
    advanced = emptyAdvanced();
    fileFormat = '';
    visibility = '';
    source = '';
    pageNumber = 0;
    selected = [];
    mobileNav = false;
    context = null;
    if (changed) {
      navigationTick++;
      navigating = true;
      try {
        await goto(destination);
      } finally {
        navigating = false;
      }
    }
    await loadSectionData(next);
  }
  function choose(m: Media, index: number, e: MouseEvent) {
    if (e.shiftKey) {
      const range = images
        .slice(Math.min(lastSelected, index), Math.max(lastSelected, index) + 1)
        .map((i) => i.id);
      selected = [...new Set([...selected, ...range])];
    } else {
      selected = selected.includes(m.id) ? selected.filter((s) => s !== m.id) : [...selected, m.id];
    }
    lastSelected = index;
  }
  async function favorite(m: Media) {
    try {
      Object.assign(m, await api<Media>(`/images/${m.id}`, 'PATCH', { favorite: !m.favorite }));
      if (stats) stats.summary.favorites += m.favorite ? 1 : -1;
      toast(m.favorite ? 'Added to favorites' : 'Removed from favorites');
    } catch (e) {
      toast((e as Error).message);
    }
  }
  function askDelete(targets: Media[]) {
    deleteTargets = targets;
    modal = 'delete';
    context = null;
  }
  async function trash() {
    busy = true;
    try {
      await Promise.all(deleteTargets.map((m) => api(`/images/${m.id}`, 'DELETE')));
      toast(
        `${deleteTargets.length === 1 ? 'Image' : deleteTargets.length + ' images'} moved to trash`
      );
      if (view && deleteTargets.some((m) => m.id === view?.id)) view = null;
      modal = '';
      selected = [];
      await refresh();
    } catch (e) {
      toast((e as Error).message);
    } finally {
      busy = false;
    }
  }
  async function restore(m: Media) {
    try {
      await api(`/images/${m.id}`, 'PATCH', { restore: true });
      toast('Image restored');
      refresh();
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function animateView(nextImage: Media | null) {
    if (!document.startViewTransition || motionLevel() !== 'full') {
      view = nextImage;
      return;
    }
    transitionImage = nextImage?.id || view?.id || '';
    await tick();
    const transition = document.startViewTransition(async () => {
      view = nextImage;
      await tick();
    });
    try {
      await transition.finished;
    } catch {
      /* A second interaction can skip an animation. */
    }
    transitionImage = '';
  }
  function openCreate(kind: 'folder' | 'collection') {
    formName = '';
    formError = '';
    destination = folder;
    modal = kind;
  }
  async function create() {
    busy = true;
    formError = '';
    try {
      if (modal === 'folder')
        await api('/folders', 'POST', {
          name: formName,
          parent_id: destination || null,
          color: formColor
        });
      else if (modal === 'collection') await api('/collections', 'POST', { name: formName });
      else if (modal === 'rename')
        await api(`/folders/${folder}`, 'PATCH', {
          name: formName,
          parent_id: destination || null
        });
      else if (modal === 'move') {
        await Promise.all(
          selected.map((id) =>
            api(
              `/images/${id}`,
              'PATCH',
              destination ? { folder_id: destination } : { clear_folder: true }
            )
          )
        );
        selected = [];
      } else if (modal === 'tag') {
        await Promise.all(
          selected.map((id) => {
            const m = images.find((m) => m.id === id)!;
            return api(`/images/${id}`, 'PATCH', {
              tags: [
                ...new Set([
                  ...m.tags,
                  ...formName
                    .split(',')
                    .map((v) => v.trim())
                    .filter(Boolean)
                ])
              ]
            });
          })
        );
        selected = [];
      }
      modal = '';
      toast('Saved to your workspace');
      await refresh();
    } catch (e) {
      formError = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  async function copyImageLink(m: Media, gif = false) {
    context = null;
    try {
      const resolveLink = async () => {
        await refreshImageSlug(m);
        const url = new URL(direct(m, gif ? 'gif' : m.extension), location.origin);
        if (gif) {
          toast('Preparing your GIF…');
          const r = await fetch(url);
          if (!r.ok) {
            const e = await r.json();
            throw new Error(e.error);
          }
        }
        return url.toString();
      };
      await copy(resolveLink());
      toast(
        m.visibility === 'private'
          ? 'Private link copied · sign-in required'
          : gif
            ? 'GIF URL copied'
            : 'Direct link copied'
      );
    } catch (e) {
      toast((e as Error).message);
    }
  }
  function next(direction: number) {
    if (!view) return;
    const i = images.findIndex((m) => m.id === view?.id);
    view = images[(i + direction + images.length) % images.length];
  }
  function keys(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest('[contenteditable="true"], .cm-editor')) return;
    if ((e.metaKey || e.ctrlKey) && e.key === 'k') {
      e.preventDefault();
      modal = modal === 'command' ? '' : 'command';
      commandSearch = '';
      return;
    }
    if ((e.target as HTMLElement).matches('input,textarea,select')) return;
    if (e.key === 'Escape') {
      context = null;
      selected = [];
      modal = '';
      mobileNav = false;
    }
    if (view || uploading || modal) return;
    if (e.key === 'u' && can('upload')) {
      uploadFiles = [];
      uploading = true;
    }
    if (e.key === '/') {
      e.preventDefault();
      searchInput?.focus();
    }
    if (e.key === '?') modal = 'shortcuts';
    if ((e.ctrlKey || e.metaKey) && e.key === 'a' && isGallery) {
      e.preventDefault();
      selected = images.map((m) => m.id);
    }
    if (e.key === 'Delete' && selected.length)
      askDelete(images.filter((m) => selected.includes(m.id)));
  }
  async function saveSettings() {
    if (!user) return;
    try {
      user.settings = await api<Record<string, unknown>>('/settings', 'PATCH', {
        theme,
        motion,
        density,
        accent,
        layout,
        thumbnail_size: thumbnailSize,
        gallery_spacing: gallerySpacing,
        motion_intensity: motionIntensity,
        transparency,
        background_effects: backgroundEffects
      });
      toast('Your preferences are saved');
    } catch (e) {
      toast((e as Error).message);
    }
  }
  async function logout() {
    await api('/auth/logout', 'POST');
    user = null;
    stats = null;
    galleryImages = [];
    galleryTotal = 0;
    resultKey = '';
  }
  async function addCollection(id: string) {
    try {
      await api(`/collections/${id}/images`, 'POST', { image_ids: selected });
      toast('Images added to collection');
      selected = [];
      collectionPicker = false;
      refresh();
    } catch (e) {
      toast((e as Error).message);
    }
  }
  function paste(e: ClipboardEvent) {
    if (
      page === 'editor' ||
      page === 'compressor' || page === 'files' ||
      uploading ||
      document.querySelector('[role="dialog"]')
    )
      return;
    if (!user || !can('upload')) return;
    const files = pastedImages(e);
    if (files.length) {
      e.preventDefault();
      uploadFiles = files;
      uploading = true;
    }
  }
  function windowDrop(e: DragEvent) {
    if (!e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    dragDepth = 0;
    dropActive = false;
    if (page === 'files' || page === 'editor' || page === 'compressor') return;
    if (!user || !can('upload') || uploading) return;
    uploadFiles = Array.from(e.dataTransfer.files);
    uploading = true;
  }
</script>

<svelte:head>
  <title>{pageTitle} · {appName}</title><meta
    name="description"
    content={$branding.description}
  />
</svelte:head>
<svelte:window
  onkeydown={keys}
  onpaste={paste}
  ondragenter={(e) => {
    if (page === 'files' || page === 'editor' || page === 'compressor') return;
    if (e.dataTransfer?.types.includes('Files') && user && !uploading) {
      e.preventDefault();
      dragDepth++;
      dropActive = true;
    }
  }}
  ondragleave={() => {
    dragDepth--;
    if (dragDepth <= 0) dropActive = false;
  }}
  ondragover={(e) => {
    if (e.dataTransfer?.types.includes('Files')) e.preventDefault();
  }}
  ondrop={windowDrop}
/>
{#if booting}<div class="boot-screen">
    <img src="/favicon.svg" alt="Luma" />
    <div class="loading-line"></div>
    <span>Finding your focus…</span>
  </div>
{:else if bootError}<StatusPage kind="503" message={bootError} retry={boot} />
{:else if !initialized}<Setup onready={boot} />
{:else if !user}<Auth {initialized} {appName} options={authOptions} onready={boot} />
{:else}
  <div inert={!!view} class="app-shell">
    {#if mobileNav}<button
        class="sidebar-shade"
        aria-label="Close navigation"
        onclick={() => (mobileNav = false)}
      ></button>{/if}
    <aside class="sidebar" class:mobile-open={mobileNav}>
      <a
        class="brand"
        href="/"
        onclick={(e) => {
          e.preventDefault();
          go('library');
        }}
      >
        <Brand />
      </a>
      <button class="workspace-button" onclick={() => go('settings')}>
        <span class="workspace-avatar">
          <Avatar name={user.name} image={user.avatar_image} />
        </span><span>
          <strong>{user.name.split(' ')[0]}'s workspace</strong><small>Personal space</small>
        </span><Icon name="down" size={14} />
      </button>
      <div class="nav-label">WORKSPACE</div>
      <nav aria-label="Main navigation">
        {#each nav.filter(([key]) => allowedPage(key)) as [key, icon, label]}<button
            class:active={page === key && !folder && !collection}
            aria-current={page === key && !folder && !collection ? 'page' : undefined}
            onclick={() => go(key)}
          >
            <Icon name={icon} size={18} /><span>
              {label}
            </span>{#if key === 'favorites' && stats?.summary.favorites}<span class="nav-count">
                {stats.summary.favorites}
              </span>{/if}
          </button>{/each}
      </nav>
      {#if can('library')}<div class="nav-label folder-label">
          <span>YOUR FOLDERS</span><button
            class="icon-button"
            aria-label="Create folder"
            onclick={() => openCreate('folder')}
          >
            <Icon name="plus" size={14} />
          </button>
        </div>
        <nav class="folder-nav" aria-label="Folders">
          {#each folders.slice(0, 8) as f}<button
              class:active={folder === f.id}
              aria-current={folder === f.id ? 'page' : undefined}
              style:padding-left={f.parent_id ? '27px' : '12px'}
              onclick={() => go('library', f.id)}
              ondragover={(e) => e.preventDefault()}
              ondrop={async (e) => {
                const id = e.dataTransfer?.getData('text/luma-image');
                if (id) {
                  e.preventDefault();
                  await api(`/images/${id}`, 'PATCH', { folder_id: f.id });
                  toast('Image moved');
                  refresh();
                }
              }}
            >
              <Icon name="folder" size={16} /><span>{f.name}</span><span class="folder-count">
                {f.count}
              </span>
            </button>{/each}{#if !folders.length}<button
              class="subtle-nav"
              onclick={() => openCreate('folder')}
            >
              <Icon name="plus" size={15} />Create your first folder
            </button>{/if}
        </nav>
      {/if}
      <div class="nav-label tools-label">TOOLS</div>
      <nav aria-label="Tools">
        {#if authOptions.upload_requests && can('share') && can('upload')}<button
            class:active={page === 'requests'}
            aria-current={page === 'requests' ? 'page' : undefined}
            onclick={() => go('requests')}
          >
            <Icon name="folderplus" /><span>Upload requests</span>
          </button>{/if}
        {#if authOptions.explore}<a class="nav-explore" href="/explore">
            <Icon name="globe" /><span>Public Explore</span>
          </a>{/if}
        {#if can('upload')}<button class:active={page === 'sharex'} aria-current={page === 'sharex' ? 'page' : undefined} onclick={() => go('sharex')}>
            <Icon name="camera" /><span>ShareX integration</span>
          </button>{/if}{#if can('library')}<button
            class:active={page === 'analytics'}
            aria-current={page === 'analytics' ? 'page' : undefined}
            onclick={() => go('analytics')}
          >
            <Icon name="analytics" /><span>Analytics</span>
          </button><button
            class:active={page === 'integrations'}
            aria-current={page === 'integrations' ? 'page' : undefined}
            onclick={() => go('integrations')}
          >
            <Icon name="code" /><span>Integrations</span>
          </button><button class:active={page === 'trash'} aria-current={page === 'trash' ? 'page' : undefined} onclick={() => go('trash')}>
            <Icon name="trash" /><span>Trash</span>{#if stats?.summary.trash}<span
                class="nav-count"
              >
                {stats.summary.trash}
              </span>{/if}
          </button>{/if}
      </nav>
      <div class="sidebar-bottom">
        {#if stats}<div class="storage-card">
            <div>
              <Icon name="storage" size={16} /><span>Your storage</span><strong>
                {((stats.summary.storage / stats.quota) * 100).toFixed(1)}%
              </strong>
            </div>
            <div class="progress">
              <i style:width={`${Math.max(0.5, (stats.summary.storage / stats.quota) * 100)}%`}></i>
            </div>
            <p><strong>{bytes(stats.summary.storage)}</strong> of {bytes(stats.quota)} used</p>
          </div>{/if}<button class="settings-link" onclick={() => go('settings')}>
          <Icon name="settings" size={17} />Settings<Icon name="down" size={13} />
        </button>
        <div class="selfhosted">
          <Icon name="server" size={12} />Self-hosted. Entirely yours.<button
            aria-label="Keyboard shortcuts"
            onclick={() => (modal = 'shortcuts')}
          >
            <Icon name="keyboard" size={15} />
          </button>
        </div>
      </div>
    </aside>
    <div class="main-shell" class:navigating>
      <header class="topbar">
        <div class="breadcrumb">
          <button
            class="icon-button mobile-menu"
            aria-label="Open navigation"
            onclick={() => (mobileNav = true)}
          >
            <Icon name="menu" />
          </button><Icon name="panel" size={17} /><span class="crumb-separator">/</span><span>
            Workspace
          </span><span class="crumb-separator">/</span><strong>
            {folderObject?.name || collectionObject?.name || pageTitle}
          </strong>
        </div>
        <div class="topbar-right">
          <button
            class="command-trigger"
            aria-label="Open command palette"
            onclick={() => {
              modal = 'command';
              commandSearch = '';
            }}
          >
            <Icon name="search" size={15} /><span>Search anything…</span><kbd>⌘ K</kbd>
          </button><span class="topbar-divider"></span><button
            class="icon-button"
            aria-label="Open keyboard shortcuts"
            onclick={() => (modal = 'shortcuts')}
          >
            <Icon name="keyboard" size={18} />
          </button><Notifications
            {user}
            {toast}
            preferences={async (patch) => {
              const saved = await api<Record<string, unknown>>('/settings', 'PATCH', patch);
              if (user) user.settings = saved;
            }}
          /><button
            class="account-avatar"
            aria-label="Account settings"
            onclick={() => {
              go('settings');
              settingsTab = 'account';
            }}
          >
            <Avatar name={user.name} image={user.avatar_image} />
          </button>
        </div>
      </header>
      <main class="main-content" class:gallery-page={isGallery} class:page-enter-a={navigationTick % 2 === 1} class:page-enter-b={navigationTick > 0 && navigationTick % 2 === 0}>
        {#if can('library')}
          {#key user.id}
            <div hidden={page !== 'files'}>
              <Files {editVideo} active={page === 'files'} canUpload={can('upload')} canShare={can('share')} {refresh} revision={filesRevision} openFileId={route.url.searchParams.get('file') || ''}/>
            </div>
            <div hidden={page !== 'compressor'}>
              <Compressor active={page === 'compressor' && !uploading} />
            </div>
            <div hidden={page !== 'editor'}>
              <div class="media-editor-tabs" style="display:flex;gap:12px;flex-wrap:wrap;margin:24px 0 8px" role="group" aria-label="Editor type"><button class="button" class:primary={editorMode === 'image'} aria-pressed={editorMode === 'image'} onclick={() => editorMode = 'image'}>Image editor</button><button class="button" class:primary={editorMode === 'video'} aria-pressed={editorMode === 'video'} onclick={() => editorMode = 'video'}>Video & GIF editor</button></div>
              <div hidden={editorMode !== 'video'}>{#key videoSource}<VideoStudio active={page === 'editor' && editorMode === 'video'} incoming={videoSource} {takeLinkRequest} canUpload={can('upload')} canShare={can('share')} {refresh} editFrame={(file) => { capturedFrame = file; editorMode = 'image'; }}/>{/key}</div>
              <div hidden={editorMode !== 'image'}>
              <ImageStudio
                owner={user.id}
                active={page === 'editor' && !uploading && editorMode === 'image'}
                incoming={capturedFrame}
                canUpload={can('upload')}
                canShare={can('share')}
                {maxUploadMB}
                {toast}
                {refresh}
              />
              </div>
            </div>
          {/key}
        {/if}
        {#if isGallery}
          <div class="page-heading gallery-heading">
            <div class="eyebrow">
              {page === 'trash'
                ? 'NOT GONE. JUST OUT OF SIGHT.'
                : folder
                  ? 'A PLACE FOR YOUR IDEAS'
                  : collection
                    ? 'CURATED BY YOU'
                    : 'COLLECT. CREATE. KEEP.'}
            </div>
            <div class="heading-row">
              <div>
                <h1>
                  {heading.endsWith('.') ? heading.slice(0, -1) : heading}<span>
                    {heading.endsWith('.') ? '.' : ''}
                  </span>
                </h1>
                <p>
                  {page === 'favorites'
                    ? 'The images you keep coming back to.'
                    : page === 'trash'
                      ? 'Restore an image or let it go. Trash is retained for 30 days.'
                      : folder || collection
                        ? `${total} ${total === 1 ? 'image' : 'images'} in this ${folder ? 'folder' : 'collection'}. Right where they belong.`
                        : 'Images, videos, audio and files. Your media in one place.'}
                </p>
              </div>
              <div class="heading-actions">
                {#if page === 'trash'}<button
                    class="button danger"
                    disabled={!images.length}
                    onclick={() => (modal = 'purge')}
                  >
                    <Icon name="trash" />Empty trash
                  </button>{:else}<button class="button" onclick={() => openCreate('folder')}>
                    <Icon name="folderplus" size={17} />New folder
                  </button><button
                    class="button primary"
                    onclick={() => {
                      uploadFiles = [];
                      uploading = true;
                    }}
                  >
                    <Icon name="plus" size={18} />Upload media<kbd>U</kbd>
                  </button>{/if}
              </div>
            </div>
          </div>
          {#if page === 'library' && !folder && !collection && !search && pageNumber === 0}<div
              class="library-intro"
            >
              <button
                class="quick-upload"
                onclick={() => {
                  uploadFiles = [];
                  uploading = true;
                }}
              >
                <div class="quick-upload-icon"><Icon name="upload" size={22} /></div>
                <div>
                  <small class="upload-eyebrow">YOUR NEXT GREAT THING STARTS HERE</small>
                  <strong>A home for everything you create.</strong><span>
                    Drop media here, or click to upload
                  </span>
                </div>
                <div class="upload-art" aria-hidden="true">
                  <span class="art-frame art-frame-back"><Icon name="code" size={25} /></span>
                  <span class="art-frame art-frame-front"><Icon name="image" size={30} /></span>
                  <span class="art-spark">✦</span>
                </div>
                <span class="upload-formats">
                  Images, videos, audio & more<Icon name="plus" size={20} />
                </span>
              </button>
            </div>{/if}
          {#if page === 'library' && !folder && !collection && !search && folders.length > 0}<section
              class="folder-strip"
            >
              <div class="section-heading">
                <h3><Icon name="folder" size={16} />Your folders</h3>
                <button class="text-button" onclick={() => go('folders')}>
                  View all<Icon name="right" size={14} />
                </button>
              </div>
              <div class="folder-quick-grid">
                {#each folders.filter((f) => !f.parent_id).slice(0, 4) as f}<button
                    class="folder-quick"
                    onclick={() => go('library', f.id)}
                  >
                    <span class="folder-color" style:--folder-color={f.color}>
                      <Icon name="folder" size={22} />
                    </span><span>
                      <strong>{f.name}</strong><small>
                        {f.count}
                        {f.count === 1 ? 'image' : 'images'}
                      </small>
                    </span><Icon name="right" size={15} />
                  </button>{/each}
              </div>
            </section>{/if}
          <div class="library-toolbar">
            <div class="library-tabs">
              <button
                class:active={page !== 'favorites' && fileFormat !== 'gif'}
                onclick={() => {
                  fileFormat = ''; pageNumber = 0;
                  if (page === 'favorites') go('library');
                }}
              >
                {page === 'trash'
                  ? 'Recently deleted'
                  : folder || collection
                    ? 'Images'
                    : 'Unfiled images'} <span class="count">{total}</span>
              </button><button class:active={fileFormat === 'gif'} aria-pressed={fileFormat === 'gif'} onclick={() => { fileFormat = fileFormat === 'gif' ? '' : 'gif'; pageNumber = 0; }}>GIFs</button>{#if page !== 'trash' && !folder && !collection}<button
                  class:active={page === 'favorites'}
                  onclick={() => go('favorites')}
                >
                  Favorites<Icon name="star" size={14} />
                </button>{/if}
            </div>
            <div class="library-controls">
              <div class="search-box">
                <Icon name="search" size={15} /><input
                  aria-label="Search library"
                  bind:this={searchInput}
                  bind:value={search}
                  placeholder="Search media…"
                  onfocus={() => (suggestions = true)}
                  onblur={() => setTimeout(() => (suggestions = false), 150)}
                  onkeydown={(e) => {
                    if (e.key === 'ArrowDown') {
                      e.preventDefault();
                      suggestionIndex =
                        (suggestionIndex + 1) % Math.max(1, searchSuggestions.length);
                    } else if (e.key === 'ArrowUp') {
                      e.preventDefault();
                      suggestionIndex = Math.max(0, suggestionIndex - 1);
                    } else if (e.key === 'Enter') {
                      e.preventDefault();
                      rememberSearch(
                        suggestionIndex >= 0 ? searchSuggestions[suggestionIndex] || search : search
                      );
                    } else if (e.key === 'Escape') {
                      suggestions = false;
                    }
                  }}
                  aria-expanded={suggestions && searchSuggestions.length > 0}
                  aria-controls="library-suggestions"
                  role="combobox"
                />{#if suggestions && searchSuggestions.length}<div
                    id="library-suggestions"
                    class="search-suggestions"
                    role="listbox"
                    aria-label="Search suggestions"
                  >
                    {#each searchSuggestions as suggestion, index}<button
                        type="button"
                        role="option"
                        aria-selected={suggestionIndex === index}
                        class:active={suggestionIndex === index}
                        onmousedown={(e) => e.preventDefault()}
                        onclick={() => rememberSearch(suggestion)}
                      >
                        <Icon name="search" size={14} />{suggestion}
                      </button>{/each}
                  </div>{/if}<kbd>/</kbd>
              </div>
              <button
                class="button small filter-toggle"
                class:active={filters || fileFormat || visibility || source || hasAdvanced}
                onclick={() => (filters = !filters)}
              >
                <Icon
                  name="filters"
                  size={15}
                />Filters{#if fileFormat || visibility || source || hasAdvanced}<span
                    class="filter-dot"
                  ></span>{/if}
              </button><select
                use:customSelect={sort}
                class="sort-select"
                aria-label="Sort images"
                bind:value={sort}
              >
                <option value="newest">Newest first</option><option value="oldest">
                  Oldest first
                </option><option value="name">Name A–Z</option><option value="size">
                  Largest first
                </option><option value="views">Most requested</option><option value="downloads">
                  Most downloaded
                </option><option value="dimensions">Largest dimensions</option><option
                  value="width"
                >
                  Widest first
                </option><option value="height">Tallest first</option><option value="format">
                  File format
                </option><option value="rating">Highest rated</option><option value="modified">
                  Recently modified
                </option>
              </select>
              <div class="view-switch">
                <button
                  class:active={layout === 'masonry'}
                  aria-label="Masonry view"
                  title="Masonry view"
                  onclick={() => (layout = 'masonry')}
                >
                  <Icon name="grid" size={16} />
                </button><button
                  class:active={layout === 'grid'}
                  aria-label="Square grid view"
                  title="Square grid"
                  onclick={() => (layout = 'grid')}
                >
                  <Icon name="grip" size={17} />
                </button><button
                  class:active={layout === 'list'}
                  aria-label="List view"
                  title="List view"
                  onclick={() => (layout = 'list')}
                >
                  <Icon name="list" size={18} />
                </button>
                <button
                  class:active={layout === 'compact'}
                  aria-label="Compact view"
                  title="Compact view"
                  onclick={() => (layout = 'compact')}
                >
                  <Icon name="grid" size={12} />
                </button><button
                  class:active={layout === 'large'}
                  aria-label="Large preview view"
                  title="Large previews"
                  onclick={() => (layout = 'large')}
                >
                  <Icon name="image" size={18} />
                </button>
              </div>
            </div>
          </div>
          {#if filters}<div class="filter-panel" transition:fly={{ y: -8, duration: 150 }}>
              <label>
                File format<select use:customSelect={fileFormat} bind:value={fileFormat}>
                  <option value="">
                    All formats
                  </option>{#each ['jpg', 'png', 'webp', 'gif'] as f}<option value={f}>
                      {f.toUpperCase()}
                    </option>{/each}
                </select>
              </label><label>
                Visibility<select use:customSelect={visibility} bind:value={visibility}>
                  <option value="">All visibility</option><option value="private">
                    Private
                  </option><option value="unlisted">Unlisted</option><option value="public">
                    Public
                  </option>
                </select>
              </label><label>
                Upload source<select use:customSelect={source} bind:value={source}>
                  <option value="">All sources</option><option value="Web">Web</option><option
                    value="ShareX"
                  >
                    ShareX
                  </option><option value="API">API</option><option value="URL">
                    Remote URL
                  </option><option value="ZIP">ZIP import</option>
                </select>
              </label><button
                class="text-button"
                onclick={() => {
                  fileFormat = '';
                  visibility = '';
                  source = '';
                  search = '';
                  advanced = emptyAdvanced();
                }}
              >
                Clear filters
              </button>
            </div>
            <LibraryControls
              bind:value={advanced}
              current={currentQuery}
              {layout}
              apply={applyView}
              {toast}
            /><label class="thumbnail-control">
              Thumbnail size<input
                type="range"
                min="180"
                max="420"
                step="20"
                bind:value={thumbnailSize}
                disabled={layout === 'list'}
                onchange={() => saveSettings()}
              />
            </label>{/if}
          {#if selected.length}<div class="selection-toolbar">
              <button
                class="selection-checkbox checked"
                aria-label="Clear selection"
                onclick={() => (selected = [])}
              >
                <Icon name="check" size={13} />
              </button><strong>{selected.length} selected</strong>{#if page === 'trash'}<button
                  class="button small"
                  onclick={async () => {
                    await Promise.all(
                      selected.map((id) => api(`/images/${id}`, 'PATCH', { restore: true }))
                    );
                    selected = [];
                    toast('Selected images restored');
                    refresh();
                  }}
                >
                  <Icon name="reset" size={14} />Restore selected
                </button>{:else}<button
                  class="button small"
                  onclick={() => {
                    destination = '';
                    formError = '';
                    modal = 'move';
                  }}
                >
                  <Icon name="move" size={14} />Move
                </button><button
                  class="button small"
                  onclick={() => {
                    formName = '';
                    formError = '';
                    modal = 'tag';
                  }}
                >
                  <Icon name="tag" size={14} />Add tags
                </button>
                <button
                  class="button small"
                  onclick={() => {
                    bulkSession += 1;
                    bulkOpen = true;
                  }}
                >
                  <Icon name="sliders" size={14} />Bulk tools
                </button>
                <div class="relative">
                  <button
                    class="button small"
                    onclick={() => (collectionPicker = !collectionPicker)}
                  >
                    <Icon name="collections" size={14} />Collection
                  </button>{#if collectionPicker}<div class="dropdown">
                      {#each collections as c}<button onclick={() => addCollection(c.id)}>
                          {c.name}
                        </button>{/each}{#if !collections.length}<span>
                          Create a collection first.
                        </span>{/if}
                    </div>{/if}
                </div>
                <button
                  class="icon-button danger-text"
                  aria-label="Delete selected images"
                  onclick={() => askDelete(images.filter((m) => selected.includes(m.id)))}
                >
                  <Icon name="trash" size={16} />
                </button>{/if}<span class="flex-spacer"></span><button
                class="text-button"
                onclick={() => (selected = images.map((m) => m.id))}
              >
                Select all
              </button>
            </div>{/if}
          {#if page === 'library' && !folder && !collection && !fileFormat}<MediaLibrary {search} openFileId={route.url.searchParams.get('file') || ''} revision={filesRevision} {editVideo} canLinkGif={can('upload') && can('share')} count={(n) => mediaCount = n}/>{/if}
          {#if loading && !images.length}<div class="skeleton-grid">
              {#each [1, 2, 3, 4, 5, 6, 7, 8] as i}<div
                  class="skeleton"
                  style:height={`${180 + (i % 3) * 70}px`}
                ></div>{/each}
            </div>
          {:else if !images.length && !(page === 'library' && !folder && !collection && mediaCount)}<div class="empty-state library-empty">
              <div class="empty-art">
                <Icon
                  name={search
                    ? 'search'
                    : page === 'favorites'
                      ? 'star'
                      : page === 'trash'
                        ? 'trash'
                        : 'image'}
                  size={42}
                /><span></span>
              </div>
              <h2>
                {search
                  ? 'Nothing in the frame.'
                  : page === 'favorites'
                    ? 'Save a little inspiration.'
                    : page === 'trash'
                      ? 'A clean slate.'
                      : 'Your next idea starts here.'}
              </h2>
              <p>
                {search
                  ? 'Try a different search or clear your filters.'
                  : page === 'favorites'
                    ? 'Tap the star on any image to keep it close.'
                    : page === 'trash'
                      ? 'Deleted images will appear here for 30 days.'
                      : 'Upload your first image. Give it a home. Make it yours.'}
              </p>
              {#if search || fileFormat || visibility || source || hasAdvanced}<button
                  class="button"
                  onclick={() => {
                    search = '';
                    fileFormat = '';
                    visibility = '';
                    source = '';
                    advanced = emptyAdvanced();
                  }}
                >
                  Clear search & filters
                </button>{:else if page !== 'trash' && page !== 'favorites'}<button
                  class="button primary"
                  onclick={() => {
                    uploadFiles = [];
                    uploading = true;
                  }}
                >
                  <Icon name="upload" />Upload your first image
                </button><span class="empty-shortcut">
                  or paste an image with <kbd>⌘ V</kbd>
                </span>{/if}
            </div>
          {:else}
            {#if layout === 'list'}<div class="media-table">
                <div class="table-head">
                  <span>Image</span><span>Dimensions</span><span>Size</span><span>Added</span><span>
                    Visibility
                  </span><span></span>
                </div>
                {#each images as m, i}<div
                    class="table-row"
                    class:selected={selected.includes(m.id)}
                  >
                    <div>
                      <button
                        class="selection-checkbox"
                        class:checked={selected.includes(m.id)}
                        aria-label={`Select ${m.title}`}
                        onclick={(e) => choose(m, i, e)}
                      >
                        {#if selected.includes(m.id)}<Icon name="check" size={12} />{/if}
                      </button><button
                        class="table-image-name"
                        disabled={!!m.deleted_at}
                        onclick={() => animateView(m)}
                      >
                        <img
                          src={m.extension === 'gif' && !m.deleted_at ? direct(m) : thumb(m)}
                          alt=""
                          style:view-transition-name={!view && transitionImage === m.id
                            ? 'luma-selected-image'
                            : 'none'}
                        /><span>
                          <strong>{m.title}</strong><small>{m.extension.toUpperCase()}</small>
                        </span>
                      </button>
                    </div>
                    <span>{m.width} × {m.height}</span><span>{bytes(m.size)}</span><span>
                      {date(m.created_at)}
                    </span><span class="visibility-label">
                      <Icon
                        name={m.visibility === 'private'
                          ? 'lock'
                          : m.visibility === 'unlisted'
                            ? 'link'
                            : 'globe'}
                        size={13}
                      />{m.visibility}
                    </span><button
                      class="icon-button"
                      aria-label={`Actions for ${m.title}`}
                      onclick={(e) =>
                        (context = {
                          image: m,
                          x: Math.min(e.clientX, window.innerWidth - 220),
                          y: Math.min(e.clientY, window.innerHeight - 310)
                        })}
                    >
                      <Icon name="more" />
                    </button>
                  </div>{/each}
              </div>
            {:else}<div
                class="media-grid"
                class:square-grid={layout === 'grid'}
                class:large-grid={layout === 'large'}
                style:--thumbnail-size={`${layout === 'large' ? 480 : layout === 'compact' ? 160 : thumbnailSize}px`}
                class:compact={density === 'compact' || layout === 'compact'}
              >
                {#each images as m, i (m.id)}<article
                    class="media-card"
                    class:selected={selected.includes(m.id)}
                    draggable="true"
                    ondragstart={(e) => e.dataTransfer?.setData('text/luma-image', m.id)}
                    oncontextmenu={(e) => {
                      e.preventDefault();
                      context = {
                        image: m,
                        x: Math.min(e.clientX, window.innerWidth - 220),
                        y: Math.min(e.clientY, window.innerHeight - 310)
                      };
                    }}
                  >
                    <div class="media-visual">
                      <button
                        class="media-open"
                        disabled={!!m.deleted_at}
                        aria-label={`Open ${m.title}`}
                        onclick={() => animateView(m)}
                      >
                        <img
                          style:view-transition-name={!view && transitionImage === m.id
                            ? 'luma-selected-image'
                            : 'none'}
                          src={m.extension === 'gif' && !m.deleted_at ? direct(m) : thumb(m)}
                          alt={m.description || m.title}
                          loading={i < 6 ? 'eager' : 'lazy'}
                          style:aspect-ratio={layout === 'grid' ? '1' : String(m.width / m.height)}
                        />
                      </button><button
                        class="selection-checkbox"
                        class:checked={selected.includes(m.id)}
                        aria-label={`Select ${m.title}`}
                        onclick={(e) => choose(m, i, e)}
                      >
                        {#if selected.includes(m.id)}<Icon name="check" size={12} />{/if}
                      </button>
                      <div class="image-top-actions">
                        <span class="format-badge">{m.extension.toUpperCase()}</span><button
                          class="image-star"
                          class:favorite={m.favorite}
                          aria-label={`${m.favorite ? 'Unfavorite' : 'Favorite'} ${m.title}`}
                          onclick={() => favorite(m)}
                        >
                          <Icon name="star" size={15} />
                        </button>
                      </div>
                      <div class="image-hover-actions">
                        <span>{m.width} × {m.height}</span><button
                          aria-label={`Copy link to ${m.title}`}
                          onclick={() => copyImageLink(m)}
                        >
                          <Icon name="link" size={16} />
                        </button><button
                          aria-label={`More actions for ${m.title}`}
                          onclick={(e) =>
                            (context = {
                              image: m,
                              x: Math.min(e.clientX, window.innerWidth - 220),
                              y: Math.min(e.clientY, window.innerHeight - 310)
                            })}
                        >
                          <Icon name="more" size={18} />
                        </button>
                      </div>
                    </div>
                    <div class="media-info">
                      <button disabled={!!m.deleted_at} onclick={() => animateView(m)}>
                        <strong>{m.title}</strong><span>
                          {bytes(m.size)}<i>·</i>{relative(m.created_at)}{#if m.rating}<i>·</i><Icon
                              name="star"
                              size={11}
                            />{m.rating}{/if}{#if m.pinned}<Icon name="pin" size={11} />{/if}
                        </span>
                      </button>{#if page === 'trash'}<button
                          class="icon-button"
                          aria-label={`Restore ${m.title}`}
                          onclick={() => restore(m)}
                        >
                          <Icon name="reset" size={15} />
                        </button>{:else}<span class="media-visibility" title={m.visibility}>
                          <Icon
                            name={m.visibility === 'private'
                              ? 'lock'
                              : m.visibility === 'unlisted'
                                ? 'link'
                                : 'globe'}
                            size={13}
                          />
                        </span>{/if}
                    </div>
                  </article>{/each}
              </div>{/if}
            <footer class="gallery-footer">
              <span>
                {total > 60
                  ? `${pageNumber * 60 + 1}–${Math.min((pageNumber + 1) * 60, total)} of `
                  : ''}{total}
                {total === 1 ? 'image' : 'images'}{search
                  ? ' matching your search'
                  : ' in your space'}
              </span>{#if total > 60}<div>
                  <button
                    class="button small"
                    disabled={pageNumber === 0}
                    onclick={() => pageNumber--}
                  >
                    Previous
                  </button><button
                    class="button small"
                    disabled={(pageNumber + 1) * 60 >= total}
                    onclick={() => pageNumber++}
                  >
                    Next
                  </button>
                </div>{:else}<span><Icon name="check" size={13} />You're all caught up</span>{/if}
            </footer>
          {/if}
        {:else if page === 'folders' || page === 'collections'}<Spaces
            kind={page}
            canShare={can('share')}
            {folders}
            {collections}
            {refresh}
            {go}
            {toast}
          />
        {:else if page === 'sharex'}<Profiles
            {maxUploadMB}
            {folders}
            {collections}
            {refresh}
            {toast}
          />
        {:else if page === 'analytics' || page === 'dashboard'}<Dashboard
            {user}
            {folders}
            {toast}
            dashboard={page === 'dashboard'}
            navigate={go}
            openImage={async (id) => {
              try {
                view = await api<Media>('/images/' + id);
              } catch (e) {
                toast((e as Error).message);
              }
            }}
            upload={() => (uploading = true)}
            preferences={async (settings) => {
              if (user) user.settings = await api('/settings', 'PATCH', settings);
            }}
          />
        {:else if page === 'shares'}<div class="page-heading">
            <div class="eyebrow">OUT IN THE WORLD</div>
            <div class="heading-row">
              <div>
                <h1>Made to be shared<span>.</span></h1>
                <p>Your secure links, with you in control.</p>
              </div>
              <span class="pill">
                <Icon name="link" size={14} />{shares.filter(
                  (s) => !s.revoked_at && (!s.expires_at || new Date(s.expires_at) > new Date())
                ).length} active links
              </span>
            </div>
          </div>
          {#if shares.length}<div class="share-list">
              {#each shares as s}<article class="share-row">
                  <img src={`/t/${s.image_id}.webp`} alt="" />
                  <div class="share-row-title">
                    <strong>{s.label || s.title}</strong><span>
                      {s.password_protected ? 'Password protected · ' : ''}{s.allowed_users?.length
                        ? 'Selected accounts · '
                        : ''}Created {date(s.created_at)} · {s.expires_at
                        ? 'Expires ' + date(s.expires_at)
                        : 'No expiration'}
                    </span>
                  </div>
                  <div class="share-row-policy">
                    <small>
                      {s.views || 0}{s.max_views ? ` / ${s.max_views}` : ''} image requests · {s.downloads ||
                        0}{s.max_downloads ? ` / ${s.max_downloads}` : ''} downloads
                    </small>{#if s.alias && !s.revoked_at}<button
                        class="text-button"
                        onclick={async () => {
                          try {
                            await copy(new URL(`/s/${s.alias}`, location.origin).href);
                            toast('Short link copied');
                          } catch {
                            toast('Clipboard access was denied');
                          }
                        }}
                      >
                        Copy short link
                      </button><a
                        class="text-button"
                        href={`/api/v1/shares/${s.id}/qr`}
                        download="luma-share-qr.svg"
                      >
                        Download QR code
                      </a>{/if}
                  </div>
                  <span
                    class="status-pill"
                    class:revoked={!!s.revoked_at ||
                      (!!s.expires_at && new Date(s.expires_at) < new Date())}
                  >
                    {s.revoked_at
                      ? 'Revoked'
                      : s.expires_at && new Date(s.expires_at) < new Date()
                        ? 'Expired'
                        : 'Active'}
                  </span>{#if !s.revoked_at}<button
                      class="button small"
                      onclick={async () => {
                        await api(`/shares/${s.id}`, 'DELETE');
                        shares = await api<Share[]>('/shares');
                        toast('Share link revoked');
                      }}
                    >
                      <Icon name="unlink" size={14} />Revoke link
                    </button>{/if}
                </article>{/each}
            </div>
            <p class="analytics-note">
              <Icon name="shield" size={14} />Direct capability URLs are shown once at creation.
              Short aliases can be copied here. Public and unlisted images remain accessible at
              their ordinary direct URLs.
            </p>{:else}<div class="empty-state">
              <div class="empty-art"><Icon name="link" size={40} /></div>
              <h3>Something worth sharing?</h3>
              <p>Open an image and choose Share to create<br />a secure, revocable link.</p>
              <button class="button primary" onclick={() => go('library')}>
                Explore your library
              </button>
            </div>{/if}
          <AlbumLinks {toast} />
        {:else if page === 'settings'}<div class="page-heading">
            <div class="eyebrow">A SPACE THAT FEELS LIKE YOU</div>
            <h1>Make it personal<span>.</span></h1>
            <p>A few little details. A workspace that's all yours.</p>
          </div>
          <div class="page-tabs">
            {#each ['appearance', 'account', 'storage'] as t}<button
                class:active={settingsTab === t}
                onclick={() => (settingsTab = t)}
              >
                {t[0].toUpperCase() + t.slice(1)}
              </button>{/each}{#if user.permissions?.some((p) => p === '*' || p.startsWith('admin:') || p === 'moderate')}<button
                onclick={() => go('admin')}
              >
                Administration<Icon name="shield" size={14} />
              </button>{/if}
          </div>
          <section class="panel settings-panel">
            {#if settingsTab === 'appearance'}<Appearance
                bind:theme
                bind:motion
                bind:density
                bind:accent
                bind:spacing={gallerySpacing}
                bind:intensity={motionIntensity}
                bind:transparency
                bind:effects={backgroundEffects}
                save={saveSettings}
              />{:else if settingsTab === 'account'}<Account
                {user}
                {logout}
                {toast}
              />{:else if stats}<h3>Space for what matters.</h3>
              <div class="storage-large">
                <strong>{bytes(stats.summary.storage)}</strong><span>
                  of {bytes(stats.quota)} used
                </span>
              </div>
              <div class="progress">
                <i style:width={`${(stats.summary.storage / stats.quota) * 100}%`}></i>
              </div>
              <div class="setting-row">
                <div>
                  <h4>{bytes(stats.quota - stats.summary.storage)} available</h4>
                  <p>Storage includes images in trash.</p>
                </div>
                <button class="button" onclick={() => go('trash')}>
                  <Icon name="trash" />Review trash
                </button>
              </div>
              <p class="form-hint">
                Storage providers and quotas are configured by your administrator. Moving images
                between folders keeps their direct links intact.
              </p>{/if}
          </section>
        {:else if page === 'integrations'}<Integrations {user} {toast} />
        {:else if page === 'requests'}<UploadRequests {folders} {toast} />
        {:else if page === 'admin'}<Admin {user} {toast} />
        {/if}
      </main>
    </div>
  </div>
{/if}
{#if uploading}<Upload
    {folders}
    {collections}
    {maxUploadMB}
    defaultFolder={page === 'library' ? folder : ''}
    initialFiles={uploadFiles}
    close={() => (uploading = false)}
    done={() => { void refresh(); }}
    openFile={(id) => { uploading = false; void goto(`/?file=${encodeURIComponent(id)}`); }}
    {toast}
  />{/if}
{#if view}{#key view.id}<Viewer
      image={view}
      bind:slideshow
      bind:slideshowSeconds
      bind:fullscreen={viewerFullscreen}
      {folders}
      {collections}
      close={() => animateView(null)}
      transitionName={transitionImage ? 'luma-selected-image' : ''}
      changed={refresh}
      removed={(m) => askDelete([m])}
      previous={() => next(-1)}
      next={() => next(1)}
      {toast}
    />{/key}{/if}
{#if context}{@const m = context.image}<button
    class="context-shade"
    aria-label="Close image actions"
    onclick={() => (context = null)}
  ></button>
  <div
    class="context-menu"
    style:left={`${context.x}px`}
    style:top={`${context.y}px`}
    transition:fly={{ y: 5, duration: 100 }}
  >
    <span class="context-label">{m.title}</span>{#if page !== 'trash'}<button
        onclick={() => {
          view = m;
          context = null;
        }}
      >
        <Icon name="expand" />Open image<kbd>↵</kbd>
      </button><button onclick={() => copyImageLink(m)}>
        <Icon name="link" />Copy direct link
      </button><button onclick={() => copyImageLink(m, true)}>
        <Icon name="copy" />Copy as GIF<span class="tiny-badge">GIF</span>
      </button><button
        onclick={() => {
          favorite(m);
          context = null;
        }}
      >
        <Icon name="star" />{m.favorite ? 'Remove favorite' : 'Add to favorites'}
      </button><button
        onclick={async () => {
          Object.assign(m, await api<Media>(`/images/${m.id}`, 'PATCH', { pinned: !m.pinned }));
          context = null;
          refresh();
        }}
      >
        <Icon name="pin" />{m.pinned ? 'Unpin image' : 'Pin image'}
      </button><button
        onclick={() => {
          advanced = emptyAdvanced();
          advanced.similar = m.id;
          filters = true;
          context = null;
          pageNumber = 0;
        }}
      >
        <Icon name="image" />Find similar images
      </button><button
        onclick={() => {
          selected = [m.id];
          destination = m.folder_id || '';
          modal = 'move';
          context = null;
        }}
      >
        <Icon name="folder" />Move to folder
      </button><a href={direct(m) + '?download=true'} download onclick={() => (context = null)}>
        <Icon name="download" />Download original
      </a>
      <div class="menu-separator"></div>{/if}
    {#if page === 'trash'}<button
        onclick={() => {
          restore(m);
          context = null;
        }}
      >
        <Icon name="reset" />Restore image
      </button>{:else}<button class="danger-text" onclick={() => askDelete([m])}>
        <Icon name="trash" />Move to trash
      </button>{/if}
  </div>{/if}
{#if modal === 'folder' || modal === 'collection' || modal === 'rename' || modal === 'move' || modal === 'tag'}<Modal
    title={modal === 'folder'
      ? 'A home for your ideas'
      : modal === 'collection'
        ? 'Start a new collection'
        : modal === 'rename'
          ? 'Organize your folder'
          : modal === 'move'
            ? 'Move selected images'
            : 'A little more context'}
    subtitle={modal === 'move' ? 'Existing direct links will stay the same.' : ''}
    close={() => (modal = '')}
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        create();
      }}
    >
      {#if modal !== 'move'}<label>
          {modal === 'tag' ? 'Tags, separated by commas' : 'Name'}<input
            required
            maxlength={modal === 'tag' ? 400 : 120}
            bind:value={formName}
            placeholder={modal === 'folder'
              ? 'e.g. Design inspiration'
              : modal === 'collection'
                ? 'e.g. Weekend escapes'
                : modal === 'tag'
                  ? 'nature, inspiration'
                  : ''}
          />
        </label>{/if}{#if modal === 'folder' || modal === 'move' || modal === 'rename'}<label>
          {modal === 'move' ? 'Destination' : 'Parent folder'}<select
            use:customSelect={destination}
            bind:value={destination}
          >
            <option value="">
              Library root
            </option>{#each folders.filter((f) => modal !== 'rename' || f.id !== folder) as f}<option
                value={f.id}
              >
                {f.name}
              </option>{/each}
          </select>
        </label>{/if}{#if modal === 'folder'}<div class="setting-row">
          <span>Folder color</span>
          <div class="accent-options">
            {#each ['#b7a1ff', '#90c7cb', '#dfb687', '#a7c799', '#e4a0b8'] as c}<button
                type="button"
                style:background={c}
                class:active={formColor === c}
                aria-label={`Folder color ${c}`}
                onclick={() => (formColor = c)}
              >
                {#if formColor === c}<Icon name="check" size={14} />{/if}
              </button>{/each}
          </div>
        </div>{/if}{#if formError}<p class="inline-error">{formError}</p>{/if}
      <div class="modal-actions">
        <button class="button" type="button" onclick={() => (modal = '')}>Cancel</button><button
          class="button primary"
          disabled={busy}
        >
          {busy
            ? 'Saving…'
            : modal === 'move'
              ? 'Move images'
              : modal === 'tag'
                ? 'Add tags'
                : modal === 'rename'
                  ? 'Save folder'
                  : 'Create ' + modal}
        </button>
      </div>
    </form>
  </Modal>{/if}
{#if modal === 'delete'}<Modal
    title={`Move ${deleteTargets.length === 1 ? 'this image' : deleteTargets.length + ' images'} to trash?`}
    close={() => (modal = '')}
  >
    <div class="delete-preview">
      {#each deleteTargets.slice(0, 4) as m}<img src={thumb(m)} alt={m.title} />{/each}
    </div>
    <p class="modal-copy">
      Direct and shared links will stop working immediately. You can restore these images from Trash
      for 30 days.
    </p>
    <div class="modal-actions">
      <button class="button" onclick={() => (modal = '')}>Keep images</button><button
        class="button danger"
        disabled={busy}
        onclick={trash}
      >
        <Icon name="trash" />Move to trash
      </button>
    </div>
  </Modal>{/if}
{#if modal === 'purge'}<Modal title="Let these images go?" close={() => (modal = '')}>
    <p class="modal-copy">
      This permanently removes all images in your trash from your library. You won't be able to
      restore them.
    </p>
    <div class="modal-actions">
      <button class="button" onclick={() => (modal = '')}>Cancel</button><button
        class="button danger"
        onclick={async () => {
          await api('/trash', 'DELETE');
          modal = '';
          toast('Trash emptied');
          refresh();
        }}
      >
        Permanently delete
      </button>
    </div>
  </Modal>{/if}
{#if modal === 'shortcuts'}<Modal
    title="A few useful shortcuts"
    subtitle="Less clicking. More creating."
    close={() => (modal = '')}
  >
    <div class="shortcut-list">
      {#each [['Command palette', '⌘ / Ctrl K'], ['Upload media', 'U'], ['Search your library', '/'], ['Paste an image', '⌘ / Ctrl V'], ['Select all images', '⌘ / Ctrl A'], ['Trash selected images', 'Delete'], ['Next / previous image', '← →'], ['Toggle favorite in viewer', 'F'], ['Reset viewer zoom', '0'], ['Close or clear selection', 'Esc'], ['Show shortcuts', '?']] as [label, key]}<div>
          <span>{label}</span><kbd>{key}</kbd>
        </div>{/each}
    </div>
  </Modal>{/if}
{#if modal === 'command'}<Modal title="Find your focus" close={() => (modal = '')}>
    <div class="command-search">
      <Icon name="search" size={20} /><input
        aria-label="Command search"
        bind:value={commandSearch}
        placeholder="Search images or jump somewhere…"
      />
    </div>
    <div class="command-results">
      {#each [...nav, ['sharex', 'camera', 'ShareX integration'], ['analytics', 'analytics', 'Analytics'], ['settings', 'settings', 'Settings']] as [key, icon, label]}{#if allowedPage(key) && label
            .toLowerCase()
            .includes(commandSearch.toLowerCase())}<button
            onclick={() => {
              go(key as Page);
              modal = '';
            }}
          >
            <Icon name={icon} /><span>{label}</span><Icon name="right" size={14} />
          </button>{/if}{/each}{#if can('library')}<button
          onclick={() => {
            go('library');
            search = commandSearch;
            modal = '';
          }}
        >
          <Icon name="search" /><span>Search library for “{commandSearch || '…'}”</span>
        </button>{/if}{#if can('upload')}<button
          onclick={() => {
            modal = '';
            uploadFiles = [];
            uploading = true;
          }}
        >
          <Icon name="upload" /><span>Upload media</span><kbd>U</kbd>
        </button>{/if}
    </div>
  </Modal>{/if}
{#if dropActive && !uploading}<div class="global-drop">
    <div>
      <Icon name="cloud" size={56} />
      <h2>Drop it like it's yours.</h2>
      <p>Add these images to your library</p>
    </div>
  </div>{/if}
<div class="toasts" aria-live="polite">
  {#each toasts as t (t.id)}<div class="toast" transition:fly={{ y: 12, duration: 180 }}>
      <span class="toast-icon"><Icon name="check" size={14} /></span>{t.text}<button
        class="icon-button"
        aria-label="Dismiss notification"
        onclick={() => (toasts = toasts.filter((v) => v.id !== t.id))}
      >
        <Icon name="close" size={13} />
      </button>
    </div>{/each}
</div>

{#if bulkOpen}{#key bulkSession}<BulkTools
      images={images.filter((i) => selected.includes(i.id))}
      close={() => (bulkOpen = false)}
      changed={refresh}
      {toast}
      canUpload={!!user && (user.permissions.includes('*') || user.permissions.includes('upload'))}
    />{/key}{/if}
{@render children()}
