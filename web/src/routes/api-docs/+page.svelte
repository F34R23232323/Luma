<script lang="ts">
  import { customSelect } from '#lib/custom-select.ts';
  import { onMount } from 'svelte';
  import Icon from '#lib/Icon.svelte';
  type Schema = {
    type?: string;
    format?: string;
    properties?: Record<string, Schema>;
    required?: string[];
    items?: Schema;
    $ref?: string;
    anyOf?: Schema[];
    description?: string;
  };
  type Operation = {
    operationId: string;
    summary: string;
    description?: string;
    tags: string[];
    parameters?: { name: string; in: string; required?: boolean; schema: Schema }[];
    requestBody?: { content: Record<string, { schema: Schema }> };
    responses: Record<string, unknown>;
    security?: unknown[];
  };
  type Entry = { method: string; path: string; operation: Operation };
  type Spec = {
    paths: Record<string, Record<string, Operation>>;
    components: { schemas: Record<string, Schema> };
  };
  let spec = $state<Spec | null>(null),
    search = $state(''),
    tag = $state('all'),
    selected = $state<Entry | null>(null),
    values = $state<Record<string, string>>({}),
    query = $state(''),
    body = $state('{}'),
    token = $state(''),
    file = $state<File | null>(null),
    acknowledged = $state(false),
    busy = $state(false),
    error = $state(''),
    result = $state(''),
    status = $state(''),
    copied = $state(false);
  const entries = $derived(
    spec
      ? Object.entries(spec.paths).flatMap(([path, methods]) =>
          Object.entries(methods).map(([method, operation]) => ({
            path,
            method: method.toUpperCase(),
            operation
          }))
        )
      : []
  );
  const tags = $derived([...new Set(entries.flatMap((e) => e.operation.tags))].sort());
  const filtered = $derived(
    entries.filter(
      (e) =>
        (tag === 'all' || e.operation.tags.includes(tag)) &&
        `${e.method} ${e.path} ${e.operation.summary}`.toLowerCase().includes(search.toLowerCase())
    )
  );
  const contentType = $derived(
    Object.keys(selected?.operation.requestBody?.content || {})[0] || ''
  );
  const bodySchema = $derived(selected?.operation.requestBody?.content[contentType]?.schema);
  const mutation = $derived(selected?.method !== 'GET');
  onMount(async () => {
    try {
      const r = await fetch('/api/v1/openapi.json');
      if (!r.ok) throw new Error('The API document could not be loaded.');
      spec = await r.json();
      const initial = entries.find((e) => e.path === '/images' && e.method === 'GET');
      if (initial) select(initial);
    } catch (e) {
      error = (e as Error).message;
    }
  });
  function resolve(s: Schema): Schema {
    return s.$ref ? spec?.components.schemas[s.$ref.split('/').pop()!] || {} : s;
  }
  function example(s: Schema, depth = 0): unknown {
    if (depth > 8) return null;
    s = resolve(s);
    if (s.anyOf) return example(s.anyOf[0], depth + 1);
    if (s.type === 'object')
      return Object.fromEntries(
        (s.required || []).map((k) => [k, example(s.properties?.[k] || {}, depth + 1)])
      );
    if (s.type === 'array') return [];
    if (s.type === 'boolean') return false;
    if (['integer', 'number'].includes(s.type || '')) return 1;
    return '';
  }
  function select(e: Entry) {
    selected = e;
    values = {};
    query = '';
    file = null;
    acknowledged = false;
    error = '';
    result = '';
    status = '';
    const s = Object.values(e.operation.requestBody?.content || {})[0]?.schema;
    body = JSON.stringify(s ? example(s) : {}, null, 2);
  }
  function endpoint() {
    if (!selected) throw new Error('Select an operation.');
    let path = selected.path;
    for (const p of selected.operation.parameters || []) {
      if (p.in === 'path') {
        const v = values[p.name]?.trim();
        if (!v || v === '.' || v === '..' || v.includes('/'))
          throw new Error('Enter a valid ' + p.name + '.');
        path = path.replace('{' + p.name + '}', encodeURIComponent(v));
      }
    }
    const qs = new URLSearchParams(query.replace(/^\?/, ''));
    return '/api/v1' + path + (qs.size ? '?' + qs : '');
  }
  async function run() {
    if (!selected) return;
    busy = true;
    error = '';
    result = '';
    status = '';
    try {
      const url = endpoint();
      if (mutation && !acknowledged)
        throw new Error('Review and acknowledge this request before sending it.');
      const headers: Record<string, string> = {};
      if (token) headers.Authorization = 'Bearer ' + token;
      for (const p of selected.operation.parameters || [])
        if (p.in === 'header' && values[p.name]) headers[p.name] = values[p.name];
      let payload: BodyInit | undefined;
      if (contentType === 'application/json') {
        JSON.parse(body);
        headers['Content-Type'] = contentType;
        payload = body;
      }
      if (contentType === 'multipart/form-data') {
        if (!file) throw new Error('Choose a file.');
        const form = new FormData();
        form.set('file', file);
        payload = form;
      }
      if (contentType === 'application/octet-stream') {
        if (!file) throw new Error('Choose a binary file or chunk.');
        headers['Content-Type'] = contentType;
        payload = file;
      }
      const started = performance.now();
      const r = await fetch(url, {
        method: selected.method,
        headers,
        body: payload,
        credentials: token ? 'omit' : 'same-origin',
        redirect: 'error',
        signal: AbortSignal.timeout(30000)
      });
      status = `HTTP ${r.status} · ${Math.round(performance.now() - started)} ms`;
      const reader = r.body?.getReader(),
        chunks: Uint8Array[] = [];
      let bytes = 0,
        truncated = false;
      if (reader)
        while (true) {
          const part = await reader.read();
          if (part.done) break;
          bytes += part.value.length;
          if (bytes > 1048576) {
            await reader.cancel();
            truncated = true;
            break;
          }
          chunks.push(part.value);
        }
      const mime = r.headers.get('content-type') || '';
      if (!mime.includes('json') && !mime.startsWith('text/')) {
        result = `Binary response: ${mime || 'unknown type'}\nContent-Length: ${r.headers.get('content-length') || 'not supplied'}\nUse a client download for binary endpoints. The explorer does not retain image or archive bytes.`;
        return;
      }
      const text = await new Blob(chunks as BlobPart[]).text();
      try {
        result = JSON.stringify(JSON.parse(text), null, 2);
      } catch {
        result = text;
      }
      if (truncated) result += '\n[Response truncated at 1 MiB]';
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
  const curl = $derived.by(() => {
    if (!selected) return '';
    let url = 'https://your-luma.example/api/v1' + selected.path;
    if (query) url += '?' + new URLSearchParams(query);
    const q = (s: string) => "'" + s.replaceAll("'", "'\\''") + "'";
    return (
      `curl --fail-with-body --request ${selected.method} ${q(url)} \\\n  --header "Authorization: Bearer $LUMA_TOKEN"` +
      (contentType === 'application/json'
        ? ` \\\n  --header 'Content-Type: application/json' \\\n  --data ${q(body)}`
        : contentType === 'multipart/form-data'
          ? ` \\\n  --form 'file=@screenshot.png'`
          : contentType === 'application/octet-stream'
            ? ` \\\n  --header 'Upload-Offset: 0' --data-binary '@chunk.bin'`
            : '')
    );
  });
  async function copy() {
    try {
      await navigator.clipboard.writeText(curl);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch {
      error = 'Clipboard access was denied. Select the example to copy it.';
    }
  }
</script>

<svelte:head>
  <title>API explorer · Luma</title><meta name="robots" content="noindex" />
</svelte:head>
<main class="docs-shell">
  <header>
    <a class="brand" href="/"><Icon name="code" size={26} />Luma <span>for developers</span></a><a
      class="button small"
      href="/"
    >
      Back to your library<Icon name="right" size={15} />
    </a>
  </header>
  <section class="docs-intro">
    <div class="eyebrow">BUILD SOMETHING CONNECTED</div>
    <h1>Your library, through an API<span>.</span></h1>
    <p>
      Explore {entries.length || 'the'} operations, inspect their contracts and send a real request to
      this instance.
    </p>
    <a class="text-button" href="/api/v1/openapi.json" download="luma-openapi.json">
      <Icon name="download" size={15} />Download OpenAPI 3.1
    </a>
  </section>
  {#if error}<p class="inline-error" role="alert">{error}</p>{/if}
  <div class="docs-grid">
    <aside aria-label="API operations">
      <label>
        Find an operation<input bind:value={search} placeholder="Images, upload, folders…" />
      </label><label>
        Category<select use:customSelect={tag} bind:value={tag}>
          <option value="all">All categories</option>{#each tags as t}<option value={t}>
              {t}
            </option>{/each}
        </select>
      </label>
      <div class="operation-list">
        {#each filtered as entry}<button
            class:active={selected?.operation.operationId === entry.operation.operationId}
            onclick={() => select(entry)}
          >
            <span class="method" class:write={entry.method !== 'GET'}>{entry.method}</span><code>
              {entry.path}
            </code>
          </button>{:else}<p>No matching operations.</p>{/each}
      </div>
    </aside>
    <section class="request-panel">
      {#if selected}<div class="request-heading">
          <span class="method" class:write={mutation}>{selected.method}</span>
          <h2>{selected.path}</h2>
        </div>
        <h3>{selected.operation.summary}</h3>
        <p class="description">{selected.operation.description}</p>
        <p class="form-hint">
          {selected.operation.security?.length
            ? 'Use your current signed-in session, or enter a personal token with the required scope. Account and administration operations require a session.'
            : 'This operation supports unauthenticated access, subject to its access rules.'} This explorer
          sends requests only to this instance. Tokens stay in memory and are never included in copied
          examples.
        </p>
        <details>
          <summary>Parameters and response contract</summary>
          <pre>{JSON.stringify(
              {
                parameters: selected.operation.parameters,
                request: bodySchema ? resolve(bodySchema) : undefined,
                responses: selected.operation.responses
              },
              null,
              2
            )}</pre>
        </details>
        <form
          onsubmit={(e) => {
            e.preventDefault();
            run();
          }}
        >
          {#each (selected.operation.parameters || []).filter((p) => p.in === 'path' || p.in === 'header') as p}<label>
              {p.name} · {p.in}<input required={p.required} bind:value={values[p.name]} />
            </label>{/each}
          <label>
            Query parameters<input bind:value={query} placeholder="limit=10&sort=newest" />
          </label>
          <p class="form-hint">
            {(selected.operation.parameters || [])
              .filter((p) => p.in === 'query')
              .map((p) => p.name)
              .join(', ') || 'No typed query parameters for this operation.'}
          </p>
          <label>
            Personal token (optional)<input
              type="password"
              autocomplete="off"
              bind:value={token}
              placeholder="Use current session"
            />
          </label>
          {#if contentType === 'application/json'}<label>
              JSON request body<textarea bind:value={body} rows="10" spellcheck="false"></textarea>
            </label>
            <p class="form-hint">
              The starter body includes required fields. Fill in real values; open the contract
              above for optional fields.
            </p>{:else if contentType}<label>
              {contentType === 'multipart/form-data' ? 'Upload file' : 'Binary body'}<input
                type="file"
                onchange={(e) => (file = e.currentTarget.files?.[0] || null)}
              />
            </label>{/if}
          {#if mutation}<label class="acknowledge">
              <input type="checkbox" bind:checked={acknowledged} />I reviewed this request. It may
              change or delete real data.
            </label>{/if}<button
            class="button primary"
            disabled={busy || (mutation && !acknowledged)}
          >
            <Icon name="play" size={16} />{busy ? 'Sending…' : 'Send request'}
          </button>
        </form>
        {#if status}<section class="response" aria-live="polite">
            <h3>{status}</h3>
            <pre>{result}</pre>
          </section>{/if}
        <section class="code-example">
          <div class="section-heading">
            <h3>cURL example</h3>
            <button class="button small" onclick={copy}>
              <Icon name="copy" size={14} />{copied ? 'Copied' : 'Copy example'}
            </button>
          </div>
          <pre>{curl}</pre>
          <p class="form-hint">
            Replace the instance address and path variables. Keep LUMA_TOKEN in your environment.
            Session-only endpoints require an authenticated cookie and matching Origin instead.
          </p>
        </section>
      {:else}<p class="form-hint">
          {spec ? 'Choose an operation to inspect its contract.' : 'Loading the API document…'}
        </p>{/if}
    </section>
  </div>
</main>

<style>
  .docs-shell {
    max-width: 1440px;
    margin: auto;
    padding: 32px 40px 80px;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 20px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 12px;
    color: var(--text);
    font-size: 22px;
    font-weight: 600;
    text-decoration: none;
  }
  .brand :global(svg) {
    color: var(--accent-ink, var(--accent));
  }
  .brand span {
    font-size: 12px;
    color: var(--muted);
    font-weight: 400;
  }
  .docs-intro {
    padding: 65px 0 36px;
  }
  .docs-intro h1 {
    font-size: 36px;
    letter-spacing: -1px;
  }
  .docs-intro h1 span {
    color: var(--accent-ink, var(--accent));
  }
  .docs-intro p {
    color: var(--muted);
    font-size: 14px;
    margin: 15px 0 22px;
  }
  .docs-grid {
    display: grid;
    grid-template-columns: 320px minmax(0, 1fr);
    gap: 28px;
  }
  aside,
  .request-panel {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 16px;
    padding: 22px;
    min-width: 0;
  }
  aside {
    align-self: start;
    position: sticky;
    top: 20px;
  }
  .operation-list {
    max-height: 65vh;
    overflow: auto;
    margin-top: 20px;
  }
  .operation-list button {
    display: flex;
    gap: 8px;
    width: 100%;
    padding: 12px 7px;
    text-align: left;
    border: 0;
    background: transparent;
    color: var(--muted);
    border-radius: 7px;
    align-items: start;
  }
  .operation-list button.active {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    color: var(--text);
  }
  .operation-list code {
    font-size: 11px;
    overflow-wrap: anywhere;
    min-width: 0;
  }
  .method {
    font-size: 9px;
    font-weight: 700;
    color: var(--accent-ink, var(--accent));
    min-width: 40px;
    line-height: 1.8;
  }
  .method.write {
    color: var(--accent-ink, var(--accent));
  }
  .request-heading {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-bottom: 18px;
  }
  .request-heading h2 {
    font-size: 19px;
    overflow-wrap: anywhere;
  }
  .request-panel h3 {
    font-size: 15px;
  }
  .description {
    font-size: 13px;
    line-height: 1.8;
    color: var(--muted);
    margin: 15px 0;
  }
  .form-hint {
    line-height: 1.8;
    overflow-wrap: anywhere;
  }
  form {
    margin: 25px 0;
  }
  label {
    margin-top: 18px;
  }
  textarea,
  pre {
    font-family: ui-monospace, monospace;
    font-size: 12px;
    line-height: 1.7;
  }
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 500px;
    overflow: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 9px;
    padding: 18px;
    margin: 14px 0;
  }
  .acknowledge {
    display: flex;
    gap: 10px;
    align-items: start;
    font-size: 12px;
    line-height: 1.7;
    margin-bottom: 20px;
  }
  .acknowledge input {
    width: 16px;
    flex-shrink: 0;
    margin-top: 3px;
  }
  details {
    margin-top: 20px;
    font-size: 12px;
    color: var(--muted);
  }
  summary {
    cursor: pointer;
  }
  .response,
  .code-example {
    border-top: 1px solid var(--line);
    padding-top: 24px;
    margin-top: 24px;
  }
  @media (max-width: 850px) {
    .docs-grid {
      grid-template-columns: minmax(0, 1fr);
    }
    aside {
      position: static;
    }
    .operation-list {
      max-height: 230px;
    }
    .docs-shell {
      padding: 22px 18px 60px;
    }
    .docs-intro {
      padding-top: 42px;
    }
    .docs-intro h1 {
      font-size: 29px;
    }
    .brand span {
      display: none;
    }
    header .button {
      font-size: 11px;
    }
    .request-panel,
    aside {
      padding: 18px;
    }
  }
</style>
