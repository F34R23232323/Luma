<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount, untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';
  import { pastedImages, readClipboardImages } from './clipboard';
  import { api, bytes, type Folder, type Collection } from './types';
  let {
    maxUploadMB = 20,
    folders,
    collections = [],
    defaultFolder = '',
    initialFiles = [],
    close,
    done,
    toast,
    openFile = () => {}
  }: {
    maxUploadMB?: number;
    folders: Folder[];
    collections?: Collection[];
    defaultFolder?: string;
    initialFiles?: File[];
    close: () => void;
    done: () => void;
    toast: (m: string) => void;
    openFile?: (id: string) => void;
  } = $props();
  type Options = {
    folder: string | null;
    collection: string | null;
    visibility: string;
    tags: string[];
    filename_pattern: string;
    format: string;
    quality: number;
    expires_hours: number | null;
    duplicates: string;
    relative_path: string;
    retain_metadata: boolean;
    use_folder_defaults: boolean;
  };
  type Item = {
    id: string;
    file: File;
    progress: number;
    offset: number;
    speed: number;
    state: 'queued' | 'uploading' | 'processing' | 'paused' | 'done' | 'error' | 'cancelled';
    intent: 'run' | 'pause' | 'cancel';
    error: string;
    session?: string;
    xhr?: XMLHttpRequest;
    url?: string;
    fileId?: string;
    results?: { filename: string; success: boolean; error?: string; image?: { url: string } }[];
    options?: Options;
  };
  let queue = $state<Item[]>([]);
  let options = $state<Options>({
    folder: untrack(() => defaultFolder) || null,
    collection: null,
    visibility: 'private',
    tags: [],
    filename_pattern: '{name}',
    format: 'original',
    quality: 90,
    expires_hours: null,
    duplicates: 'keep',
    relative_path: '',
    retain_metadata: false,
    use_folder_defaults: true
  });
  let tags = $state('');
  let concurrency = $state(3);
  let ready = $state(false);
  let running = $state(false);
  let dragging = $state(false);
  let url = $state('');
  let remoteBusy = $state(false);
  let clipboardBusy = $state(false);
  let error = $state('');
  let remoteResult = $state('');
  type Pending = {
    id: string;
    filename: string;
    size: number;
    offset: number;
    fingerprint: string | null;
    options: Options;
  };
  let pending = $state<Pending[]>([]);
  let resumeTarget = $state<Pending | null>(null);
  let resumeInput: HTMLInputElement;
  async function fingerprint(file: File) {
    return Array.from(
      new Uint8Array(await crypto.subtle.digest('SHA-256', await file.arrayBuffer()))
    )
      .map((n) => n.toString(16).padStart(2, '0'))
      .join('');
  }
  async function restoreFile(file: File) {
    if (!resumeTarget) return;
    const saved = resumeTarget;
    resumeTarget = null;
    try {
      const record = await api<Pending>(`/uploads/${saved.id}`);
      if (
        !record.fingerprint ||
        file.size !== record.size ||
        (await fingerprint(file)) !== record.fingerprint
      )
        throw new Error(
          'Choose the exact original file. Its contents must match the interrupted upload.'
        );
      queue.push({
        id: crypto.randomUUID(),
        file,
        progress: (record.offset / record.size) * 100,
        offset: record.offset,
        speed: 0,
        state: 'paused',
        intent: 'pause',
        error: '',
        session: record.id,
        options: record.options
      });
      pending = pending.filter((p) => p.id !== record.id);
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function discardPending(id: string) {
    try {
      await api(`/uploads/${id}`, 'DELETE');
      pending = pending.filter((p) => p.id !== id);
    } catch (e) {
      error = (e as Error).message;
    }
  }
  let input: HTMLInputElement;
  let folderInput: HTMLInputElement;
  let cameraInput: HTMLInputElement;
  let active = $derived(queue.some((i) => i.state === 'uploading' || i.state === 'processing'));
  let included = $derived(queue.filter((i) => i.state !== 'cancelled'));
  let total = $derived(included.reduce((n, i) => n + i.file.size, 0));
  let transferred = $derived(included.reduce((n, i) => n + (i.file.size * i.progress) / 100, 0));
  let speed = $derived(
    queue.filter((i) => i.state === 'uploading').reduce((n, i) => n + i.speed, 0)
  );
  let eta = $derived(speed > 0 ? Math.ceil((total - transferred) / speed) : 0);
  const intent = (item: Item) => item.intent;
  const archive = (item: Item) => item.file.name.toLowerCase().endsWith('.zip');
  const mediaFile = (item: Item) => /\.(mp4|m4v|webm|mp3|m4a|wav|ogg|opus|flac|pdf)$/i.test(item.file.name);
  const limit = (item: Item) => mediaFile(item) ? Math.min(20, maxUploadMB) : maxUploadMB;
  function snapshot(): Options {
    return {
      ...options,
      tags: tags
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean),
      folder: options.folder || null,
      collection: options.collection || null,
      expires_hours: options.expires_hours || null
    };
  }
  onMount(() => {
    add(initialFiles);
    api<Pending[]>('/uploads')
      .then((value) => (pending = value))
      .catch((e) => (error = e.message));
    api<Options>('/uploads/defaults')
      .then((value) => {
        // Destinations are chosen for this upload, never restored from old defaults.
        options = { ...value, folder: defaultFolder || null, relative_path: '' };
        tags = value.tags.join(', ');
        ready = true;
      })
      .catch((e) => {
        error = e.message;
      });
    return () => {
      queue.forEach((i) => i.xhr?.abort());
    };
  });
  function add(files: FileList | File[] | null) {
    if (!files) return;
    if (queue.length + files.length > 300) {
      toast('Add up to 300 files at a time.');
      return;
    }
    for (const file of Array.from(files))
      queue.push({
        id: crypto.randomUUID(),
        file,
        progress: 0,
        offset: 0,
        speed: 0,
        state: file.size > maxUploadMB * 1024 ** 2 ? 'error' : 'queued',
        intent: 'run',
        error: file.size > maxUploadMB * 1024 ** 2 ? `File exceeds ${maxUploadMB} MB limit.` : ''
      });
  }
  function paste(event: ClipboardEvent) {
    const files = pastedImages(event);
    if (!files.length) return;
    event.preventDefault();
    add(files);
  }
  async function pasteClipboard() {
    clipboardBusy = true;
    try {
      add(await readClipboardImages());
    } catch (e) {
      toast((e as Error).message);
    } finally {
      clipboardBusy = false;
    }
  }
  class UploadError extends Error {
    status: number;
    constructor(message: string, status = 0) {
      super(message);
      this.status = status;
    }
  }
  function transfer(
    item: Item,
    endpoint: string,
    body: Blob | FormData,
    chunkOffset?: number
  ): Promise<{ offset: number; id?: string; results?: NonNullable<Item['results']> }> {
    return new Promise((resolve, reject) => {
      const xhr = new XMLHttpRequest();
      item.xhr = xhr;
      const started = performance.now();
      xhr.open(chunkOffset === undefined ? 'POST' : 'PATCH', endpoint);
      xhr.timeout = archive(item) || mediaFile(item) ? 300000 : 60000;
      if (chunkOffset !== undefined) {
        xhr.setRequestHeader('Upload-Offset', String(chunkOffset));
        xhr.setRequestHeader('Content-Type', 'application/octet-stream');
      }
      xhr.upload.onprogress = (e) => {
        if (e.lengthComputable) {
          const loaded =
            chunkOffset === undefined
              ? Math.min(item.file.size, (e.loaded / e.total) * item.file.size)
              : chunkOffset + e.loaded;
          item.progress = Math.min(100, (loaded / item.file.size) * 100);
          item.speed = e.loaded / Math.max(0.1, (performance.now() - started) / 1000);
          if (e.loaded === e.total && (archive(item) || mediaFile(item))) item.state = 'processing';
        }
      };
      xhr.onload = () => {
        let data;
        try {
          data = JSON.parse(xhr.responseText);
        } catch {
          data = { error: 'Upload failed. Please retry.' };
        }
        if (xhr.status >= 200 && xhr.status < 300) resolve(data);
        else reject(new UploadError(data.error || 'Upload failed.', xhr.status));
      };
      xhr.onerror = () => reject(new UploadError('Connection interrupted.'));
      xhr.ontimeout = () => reject(new UploadError('Upload timed out.'));
      xhr.onabort = () => reject(new DOMException('Upload paused', 'AbortError'));
      xhr.send(body);
    });
  }
  async function upload(item: Item) {
    item.intent = 'run';
    item.state = 'uploading';
    item.error = '';
    item.speed = 0;
    if (!item.options) {
      item.options = snapshot();
      const path = item.file.webkitRelativePath;
      if (path.includes('/')) item.options.relative_path = path.slice(0, path.lastIndexOf('/'));
    }
    try {
      if (item.file.size > limit(item) * 1024 ** 2)
        throw new UploadError(`File exceeds ${limit(item)} MiB limit.`, 413);
      if (mediaFile(item)) {
        const body = new FormData();
        body.append('file', item.file);
        const result = await transfer(item, '/api/v1/files', body);
        if (!result.id) throw new UploadError('The server did not return a saved file. Please refresh Files & Code before retrying.');
        item.fileId = result.id;
        item.state = 'done';
        item.progress = 100;
        return;
      }
      if (archive(item)) {
        const body = new FormData();
        body.append('options', JSON.stringify(item.options));
        body.append('file', item.file);
        const result = await transfer(item, '/api/v1/uploads/archive', body);
        item.results = result.results;
        const failures = item.results?.filter((r) => !r.success).length || 0;
        item.state = 'done';
        item.progress = 100;
        item.error = failures ? `${failures} image imports failed; see details below.` : '';
        return;
      }
      if (!item.session) {
        const started = await api<{ id: string }>('/uploads', 'POST', {
          filename: item.file.name,
          size: item.file.size,
          fingerprint: await fingerprint(item.file),
          options: item.options
        });
        item.session = started.id;
      }
      const status = await api<{ offset: number; result?: { url: string } }>(
        `/uploads/${item.session}`
      );
      if (status.result) {
        item.url = status.result.url;
        item.state = 'done';
        item.progress = 100;
        return;
      }
      item.offset = status.offset;
      item.progress = (100 * item.offset) / item.file.size;
      let attempts = 0;
      while (item.offset < item.file.size && item.intent === 'run') {
        try {
          const result = await transfer(
            item,
            `/api/v1/uploads/${item.session}`,
            item.file.slice(item.offset, item.offset + 1024 * 1024),
            item.offset
          );
          item.offset = result.offset;
          item.progress = (100 * item.offset) / item.file.size;
          attempts = 0;
        } catch (e) {
          if (item.intent !== 'run') break;
          const failure = e as UploadError;
          if (
            (failure.status === 0 ||
              failure.status === 409 ||
              failure.status === 429 ||
              failure.status >= 500) &&
            attempts < 3
          ) {
            attempts++;
            item.error = `Connection interrupted. Retrying ${attempts}/3…`;
            await new Promise((r) => setTimeout(r, Math.min(4000, 500 * 2 ** attempts)));
            if (item.intent !== 'run') break;
            const current = await api<{ offset: number }>(`/uploads/${item.session}`);
            item.offset = current.offset;
            continue;
          }
          throw e;
        }
      }
      if (intent(item) === 'pause') {
        item.state = 'paused';
        return;
      }
      if (intent(item) === 'cancel') {
        await discard(item);
        return;
      }
      item.state = 'processing';
      item.error = '';
      const result = await api<{ url: string }>(`/uploads/${item.session}/complete`, 'POST');
      item.url = result.url;
      item.progress = 100;
      item.state = 'done';
    } catch (e) {
      if (intent(item) === 'pause') item.state = 'paused';
      else if (intent(item) === 'cancel') await discard(item);
      else {
        item.state = 'error';
        item.error = (e as Error).message;
      }
    } finally {
      item.speed = 0;
      item.xhr = undefined;
    }
  }
  async function start() {
    if (running || !ready) return;
    running = true;
    const before = queue.filter((i) => i.state === 'done').length;
    await Promise.all(
      Array.from({ length: concurrency }, async () => {
        while (true) {
          const item = queue.find((i) => i.state === 'queued');
          if (!item) break;
          await upload(item);
        }
      })
    );
    running = false;
    done();
    const count = queue.filter((i) => i.state === 'done').length - before;
    if (count) toast(`${count} ${count === 1 ? 'upload' : 'uploads'} complete`);
  }
  function resume(item: Item) {
    item.state = 'queued';
    item.intent = 'run';
    item.error = '';
    start();
  }
  function pause(item: Item) {
    item.intent = 'pause';
    item.xhr?.abort();
    if (item.state === 'queued') item.state = 'paused';
  }
  async function discard(item: Item) {
    item.intent = 'cancel';
    item.xhr?.abort();
    if (item.session) {
      const id = item.session;
      item.session = undefined;
      try {
        await api(`/uploads/${id}`, 'DELETE');
      } catch (e) {
        item.session = id;
        item.state = 'error';
        item.error = (e as Error).message;
        return;
      }
    }
    item.state = 'cancelled';
  }
  async function saveDefaults() {
    try {
      options = await api<Options>('/uploads/defaults', 'PUT', snapshot());
      toast('Upload defaults saved');
    } catch (e) {
      error = (e as Error).message;
    }
  }
  async function importURL() {
    remoteBusy = true;
    error = '';
    try {
      const result = await api<{ url: string }>('/uploads/remote', 'POST', {
        url,
        options: snapshot()
      });
      url = '';
      remoteResult = result.url;
      done();
      toast('Remote image added');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      remoteBusy = false;
    }
  }
  function dismiss() {
    if (active || remoteBusy) {
      toast('Finish or cancel active uploads before closing.');
      return;
    }
    if (queue.some((i) => i.session && i.state !== 'done' && i.state !== 'cancelled')) {
      toast('Resume or cancel paused uploads before closing this queue.');
      return;
    }
    close();
  }
  function finish() {
    if (active || remoteBusy || queue.some((i) => i.session && i.state !== 'done' && i.state !== 'cancelled')) {
      dismiss();
      return;
    }
    const saved = queue.findLast((i) => i.state === 'done' && i.fileId);
    dismiss();
    if (saved?.fileId) openFile(saved.fileId);
  }
</script>

<svelte:window onpaste={paste} />

<Modal
  title="Add to your library"
  subtitle="Choose files, paste an image, or import a link."
  close={dismiss}
  wide
  class="library-upload-modal"
>
  <div class="upload-body">
    <div
      class="upload-drop"
      class:dragging
      role="button"
      tabindex="0"
      onkeydown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          input.click();
        }
      }}
      onclick={() => input.click()}
      ondragover={(e) => {
        e.preventDefault();
        dragging = true;
      }}
      ondragleave={() => (dragging = false)}
      ondrop={(e) => {
        e.preventDefault();
        e.stopPropagation();
        dragging = false;
        add(e.dataTransfer?.files || null);
      }}
    >
      <div class="upload-orb"><Icon name="cloud" size={30} /></div>
      <h3>Drop images or media here</h3>
      <p>or <span>browse files</span> to get started</p>
      <small>Images and ZIP imports · Up to {maxUploadMB} MiB each<br />MP4, M4V, WebM, audio and PDF · Up to {Math.min(20, maxUploadMB)} MiB each</small>
    </div>
    <input
      class="visually-hidden"
      type="file"
      aria-label="Choose images, videos, audio, PDFs or ZIP archives"
      multiple
      accept="image/*,.zip,.mp4,.m4v,.webm,.mp3,.m4a,.wav,.ogg,.opus,.flac,.pdf"
      bind:this={input}
      onchange={() => {
        add(input.files);
        input.value = '';
      }}
    />
    <input
      class="visually-hidden"
      aria-label="Choose a folder"
      type="file"
      webkitdirectory
      multiple
      bind:this={folderInput}
      onchange={() => {
        add(folderInput.files);
        folderInput.value = '';
      }}
    />
    <input
      class="visually-hidden"
      aria-label="Take a photo"
      type="file"
      accept="image/*"
      capture="environment"
      bind:this={cameraInput}
      onchange={() => {
        add(cameraInput.files);
        cameraInput.value = '';
      }}
    />
    <input
      class="visually-hidden"
      type="file"
      aria-label="Choose original interrupted file"
      bind:this={resumeInput}
      onchange={() => {
        if (resumeInput.files?.[0]) restoreFile(resumeInput.files[0]);
        resumeInput.value = '';
      }}
    />
    {#if pending.length}<section class="pending-uploads">
        <h4>Continue an interrupted upload</h4>
        <p>Choose its original file to resume from the last confirmed chunk.</p>
        {#each pending as item}<div>
            <span>
              {item.filename}<small>{bytes(item.offset)} of {bytes(item.size)}</small>
            </span>{#if item.fingerprint}<button
                class="text-button"
                onclick={() => {
                  resumeTarget = item;
                  resumeInput.click();
                }}
              >
                Choose original
              </button>{/if}<button
              class="icon-button"
              aria-label={`Cancel interrupted ${item.filename}`}
              onclick={() => discardPending(item.id)}
            >
              <Icon name="close" />
            </button>
          </div>{/each}
      </section>{/if}
    <div class="upload-extra">
      <button class="button small" disabled={clipboardBusy} onclick={pasteClipboard}>
        <Icon name="copy" size={15} />Paste images
      </button>
      <button class="button small" onclick={() => folderInput.click()}>
        <Icon name="folder" size={15} />Choose folder
      </button><button class="button small" onclick={() => cameraInput.click()}>
        <Icon name="camera" size={15} />Take photo
      </button><span>Paste with Ctrl+V / ⌘V. Folders keep their structure.</span>
    </div>
    <p class="muted">Videos, audio and PDFs appear in your media library and save privately. The image settings below do not apply to them. Open the saved file to play it or manage sharing.</p>
    <div class="form-grid">
      <label>
        Destination folder<select
          use:customSelect={options.folder}
          bind:value={options.folder}
          disabled={running}
        >
          <option value={null}>No folder · library root</option>{#each folders as f}<option
              value={f.id}
            >
              {f.name}
            </option>{/each}
        </select>
      </label>
      <label>
        Visibility<select
          use:customSelect={options.visibility}
          bind:value={options.visibility}
          disabled={running}
        >
          <option value="private">Private · only you</option><option value="unlisted">
            Unlisted · anyone with the link
          </option><option value="public">Public</option>
        </select>
      </label>
    </div>
    <details class="upload-options">
      <summary>
        <Icon name="sliders" size={18} /><span class="summary-copy">
          <strong>Upload defaults</strong><small>Format, tags, naming and more</small>
        </span><span class="summary-chevron"><Icon name="down" size={16} /></span>
      </summary>
      <div class="options-body">
        <div class="form-grid">
          <label>
            Collection<select
              use:customSelect={options.collection}
              bind:value={options.collection}
              disabled={running}
            >
              <option value={null}>No collection</option>{#each collections as c}<option
                  value={c.id}
                >
                  {c.name}
                </option>{/each}
            </select>
          </label>
          <label>
            Automatic tags<input
              bind:value={tags}
              disabled={running}
              placeholder="screenshots, work"
              maxlength="1200"
            />
          </label>
          <label>
            Output format<select
              use:customSelect={options.format}
              bind:value={options.format}
              disabled={running}
            >
              <option value="original">Original format</option><option value="png">
                PNG
              </option><option value="jpg"> JPG </option><option value="webp">
                WebP · lossless
              </option><option value="gif">GIF</option>
            </select>
          </label>
          <label>
            JPEG quality <span>{options.quality}%</span><input
              type="range"
              min="1"
              max="100"
              bind:value={options.quality}
              disabled={running}
            />
          </label>
          <label>
            Filename pattern<input
              bind:value={options.filename_pattern}
              maxlength="120"
              disabled={running}
            /><small>{'{name} {id} {date} {time} {year} {month} {day}'}</small>
          </label>
          <label>
            Identical images<select
              use:customSelect={options.duplicates}
              bind:value={options.duplicates}
              disabled={running}
            >
              <option value="keep">Keep another library entry</option><option value="skip">
                Use existing image and its settings
              </option><option value="reject">Reject duplicate</option>
            </select>
          </label>
          <label>
            Expire after hours<input
              type="number"
              min="1"
              max="8760"
              placeholder="Never"
              bind:value={options.expires_hours}
              disabled={running}
            />
          </label>
          <label>
            Parallel uploads<select
              use:customSelect={concurrency}
              bind:value={concurrency}
              disabled={running}
            >
              {#each [1, 2, 3, 4] as n}<option value={n}>{n} at a time</option>{/each}
            </select>
          </label>
        </div>
        <button class="button small" disabled={!ready || running} onclick={saveDefaults}>
          Save as my defaults
        </button>
      </div>
    </details>
    <details class="upload-options">
      <summary>
        <Icon name="link" size={18} /><span class="summary-copy">
          <strong>Import from a URL</strong><small>Save a public image to your library</small>
        </span><span class="summary-chevron"><Icon name="down" size={16} /></span>
      </summary>
      <div class="options-body">
        <form
          class="remote-form"
          onsubmit={(e) => {
            e.preventDefault();
            importURL();
          }}
        >
          <label class="remote-url">
            Image URL<input
              type="url"
              aria-label="Remote image URL"
              placeholder="https://example.com/photo.jpg"
              required
              maxlength="2048"
              bind:value={url}
              disabled={remoteBusy}
              aria-describedby="remote-url-help"
            />
          </label><button class="button" disabled={remoteBusy || !ready || !url.trim()}>
            {remoteBusy ? 'Importing…' : 'Import image'}
          </button>
        </form>
        {#if remoteResult}<p class="remote-result">
            <span>Image imported</span><button
              class="text-button"
              onclick={async () => {
                await navigator.clipboard.writeText(remoteResult);
                toast('Direct link copied');
              }}
            >
              Copy image link
            </button>
          </p>{/if}<small id="remote-url-help">
          Paste a direct HTTP or HTTPS image link. The image uses the destination and settings
          above.
        </small>
      </div>
    </details>
    <label class="keep-camera">
      <input type="checkbox" bind:checked={options.use_folder_defaults} disabled={running} />Use
      folder defaults, including inherited settings
    </label>
    <label class="keep-camera">
      <input type="checkbox" bind:checked={options.retain_metadata} disabled={running} />Keep
      private camera metadata, including location when present
    </label>
    <p class="form-hint">
      <Icon name="shield" size={14} />Metadata is removed from delivered images. Videos, audio and PDFs retain their original bytes and metadata. Image originals
      stay unchanged when you apply effects. Paused image uploads expire after 24 hours.
    </p>
    {#if error}<p class="inline-error" role="alert">
        {error}
        <a
          href={error.toLowerCase().includes('quota') ? '/status/quota' : '/status/upload-failed'}
          target="_blank"
          rel="noreferrer"
        >
          Get help
        </a>
      </p>{/if}
    {#if queue.length}<div class="queue-summary">
        <div>
          <strong>{total ? Math.round((transferred / total) * 100) : 0}%</strong><span>
            {bytes(transferred)} of {bytes(total)}
          </span><span>
            {speed
              ? `${bytes(speed)}/s · about ${eta < 60 ? `${eta}s` : `${Math.ceil(eta / 60)}m`} left`
              : active
                ? 'Processing uploads…'
                : 'Ready when you are'}
          </span>
        </div>
        <div class="progress">
          <i style:width={`${total ? (transferred / total) * 100 : 0}%`}></i>
        </div>
      </div>
      <div class="upload-queue">
        {#each queue as item (item.id)}<div class="upload-item" data-state={item.state}>
            <div class="file-icon"><Icon name={item.state === 'done' ? 'check' : 'file'} /></div>
            <div class="upload-item-body">
              <strong>{item.file.webkitRelativePath || item.file.name}</strong><span>
                {bytes(item.file.size)} · {item.error ||
                  (item.state === 'uploading'
                    ? `${Math.round(item.progress)}% uploaded`
                    : item.state)}
              </span>{#if item.state === 'uploading'}<div class="progress">
                  <i style:width={`${item.progress}%`}></i>
                </div>{/if}
              {#if item.results}<details>
                  <summary>Archive results</summary>{#each item.results as r}<p
                      class:import-error={!r.success}
                    >
                      {r.filename} · {r.success ? 'Imported' : r.error}{#if r.image}<button
                          class="text-button"
                          onclick={async () => {
                            await navigator.clipboard.writeText(r.image!.url);
                            toast('Image link copied');
                          }}
                        >
                          Copy link
                        </button>{/if}
                    </p>{/each}
                </details>{/if}
            </div>
            {#if item.state === 'done' && item.fileId}<button class="text-button" disabled={active || remoteBusy || queue.some((i) => i.session && i.state !== 'done' && i.state !== 'cancelled')} onclick={() => { dismiss(); openFile(item.fileId!); }}>Open media</button>
            {:else if item.state === 'done' && item.url}<button
                class="icon-button"
                aria-label="Copy uploaded image URL"
                onclick={async () => {
                  await navigator.clipboard.writeText(item.url!);
                  toast('Direct link copied');
                }}
              >
                <Icon name="copy" />
              </button>
            {:else if item.state === 'uploading' && !archive(item) && !mediaFile(item)}<button
                class="text-button"
                onclick={() => pause(item)}
              >
                Pause
              </button>
            {:else if item.state === 'paused' || item.state === 'error'}<button
                class="text-button"
                onclick={() => resume(item)}
              >
                {item.state === 'paused' ? 'Resume' : 'Retry'}
              </button>{/if}
            {#if !['done', 'cancelled', 'processing'].includes(item.state)}<button
                class="icon-button"
                aria-label="Cancel upload"
                onclick={() => discard(item)}
              >
                <Icon name="close" />
              </button>{/if}
          </div>{/each}
      </div>{/if}
  </div>
  <div class="modal-actions upload-footer">
    <span class="muted">
      {queue.filter((q) => q.state === 'done').length} of {included.length} uploaded
    </span><button class="button" onclick={finish}>
      {included.length && included.every((q) => q.state === 'done') ? 'Done' : 'Close'}
    </button><button
      class="button primary"
      disabled={!ready || running || !queue.some((q) => q.state === 'queued')}
      onclick={start}
    >
      <Icon name={running ? 'loader' : 'upload'} class={running ? 'spin' : ''} />{running
        ? 'Uploading…'
        : queue.some(mediaFile) ? 'Upload files' : 'Upload images'}
    </button>
  </div>
</Modal>

<style>
  :global(.modal.library-upload-modal) {
    width: min(100%, 720px);
    display: flex;
    flex-direction: column;
    padding: 0;
    overflow: hidden;
    background: var(--surface);
  }
  :global(.library-upload-modal > .modal-header) {
    flex-shrink: 0;
    margin: 0;
    padding: 24px 28px 20px;
    border-bottom: 1px solid var(--line);
  }
  .upload-body {
    min-height: 0;
    padding: 24px 28px;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
  }
  .upload-body .form-grid > label {
    min-width: 0;
  }
  .upload-body .upload-drop {
    padding: 24px 16px;
  }
  .upload-footer {
    flex-shrink: 0;
    margin: 0;
    padding: 16px 28px;
    border-top: 1px solid var(--line);
    background: var(--surface);
  }
  .remote-result {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    font-size: 13px;
  }
  .keep-camera {
    display: flex;
    gap: 10px;
    align-items: center;
    font-size: 12px;
    color: var(--muted);
    margin: 14px 0;
  }
  .keep-camera input {
    width: 16px;
    height: 16px;
    min-height: 16px;
    flex: none;
  }

  .pending-uploads {
    padding: 16px;
    border: 1px solid var(--line);
    border-radius: 12px;
    margin: 16px 0;
  }
  .pending-uploads > p {
    font-size: 12px;
    color: var(--faint);
  }
  .pending-uploads > div {
    display: flex;
    gap: 12px;
    align-items: center;
    padding-top: 12px;
  }
  .pending-uploads span {
    flex: 1;
    overflow-wrap: anywhere;
    font-size: 13px;
  }
  .pending-uploads small {
    display: block;
    font-size: 11px;
    color: var(--faint);
    margin-top: 4px;
  }

  .upload-extra {
    display: flex;
    gap: 10px;
    align-items: center;
    margin: 12px 0 24px;
    flex-wrap: wrap;
  }
  .upload-extra > span {
    font-size: 12px;
    color: var(--faint);
    margin-left: auto;
  }
  .upload-options {
    border: 1px solid var(--line);
    border-radius: 12px;
    margin-top: 12px;
    overflow: hidden;
  }
  .upload-options summary {
    font-size: 13px;
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px;
    list-style: none;
  }
  .upload-options summary::-webkit-details-marker {
    display: none;
  }
  .upload-options summary:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -3px;
  }
  .upload-options summary:hover {
    background: var(--hover);
  }
  .summary-copy {
    flex: 1;
    min-width: 0;
  }
  .summary-copy strong {
    display: block;
    font-weight: 500;
  }
  .summary-chevron {
    color: var(--muted);
  }
  .upload-options[open] .summary-chevron {
    transform: rotate(180deg);
  }
  .options-body {
    padding: 0 16px 18px;
  }
  .remote-url {
    flex: 1;
    min-width: 0;
    margin: 0;
  }
  .remote-form .button {
    flex-shrink: 0;
  }
  .upload-options .summary-copy small {
    margin-top: 4px;
    line-height: 1.4;
  }
  .upload-options small {
    font-size: 11px;
    line-height: 1.7;
    color: var(--faint);
    display: block;
    margin-top: 6px;
  }
  .remote-form {
    display: flex;
    gap: 10px;
    align-items: end;
  }
  .remote-form input {
    flex: 1;
    min-width: 0;
  }
  .queue-summary {
    margin-top: 16px;
    padding: 16px 0;
  }
  .queue-summary > div:first-child {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-bottom: 12px;
    font-size: 12px;
    color: var(--faint);
  }
  .queue-summary strong {
    color: var(--text);
    font-size: 15px;
  }
  .queue-summary span:last-child {
    margin-left: auto;
  }
  .upload-item details {
    font-size: 12px;
    margin-top: 8px;
  }
  .upload-item details p {
    overflow-wrap: anywhere;
  }
  .upload-item details button {
    margin-left: 12px;
  }
  .import-error {
    color: var(--danger);
  }
  @media (max-width: 600px) {
    .upload-body .form-grid {
      grid-template-columns: 1fr;
    }
    :global(.library-upload-modal > .modal-header) {
      padding: 20px;
    }
    .upload-body {
      padding: 18px;
    }
    .upload-footer {
      padding: 14px 18px;
    }
    .upload-extra > span {
      margin-left: 0;
      width: 100%;
    }
    .remote-form {
      flex-direction: column;
      align-items: stretch;
    }
    .remote-url {
      width: 100%;
    }
    .queue-summary > div:first-child {
      flex-wrap: wrap;
    }
    .queue-summary span:last-child {
      margin-left: 0;
    }
    .upload-item {
      gap: 8px;
    }
    .upload-item-body strong {
      overflow-wrap: anywhere;
    }
  }
</style>
