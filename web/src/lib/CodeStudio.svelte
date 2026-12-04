<script lang="ts">
  import { onDestroy } from 'svelte';
  import { copy } from './types.ts';
  let {
    source = $bindable(''),
    filename = 'paste.ts',
    readonly = false
  }: { source?: string; filename?: string; readonly?: boolean } = $props();
  let language = $state('auto');
  let theme = $state('ink');
  let wrap = $state(true);
  let font = $state(14);
  let html = $state('');
  let detected = $state('plain text');
  let checked = $state('Preparing syntax tools…');
  let diagnostics = $state<{ line: number; column: number; message: string }[]>([]);
  let message = $state('');
  let editor = $state<HTMLTextAreaElement>();
  let worker: Worker | undefined;
  let serial = 0;
  const size = $derived(new TextEncoder().encode(source).length);
  const lines = $derived(source.split('\n').length);
  $effect(() => {
    const input = { id: ++serial, source, filename, language };
    html = '';
    diagnostics = [];
    if (size > 262144) {
      checked = 'Preview and saving are limited to 256 KiB.';
      return;
    }
    checked = 'Checking…';
    let deadline: ReturnType<typeof setTimeout>;
    const debounce = setTimeout(() => {
      worker?.terminate();
      worker = new Worker(new URL('./code.worker.ts', import.meta.url), { type: 'module' });
      worker.onmessage = ({ data }) => {
        if (data.id !== serial) return;
        clearTimeout(deadline);
        html = data.html;
        detected = data.language;
        checked = data.checked;
        diagnostics = data.diagnostics;
      };
      worker.onerror = () => {
        clearTimeout(deadline);
        checked = 'Syntax tools could not load. Plain text remains available.';
      };
      worker.postMessage(input);
      deadline = setTimeout(() => {
        worker?.terminate();
        checked = 'Syntax tools exceeded their time budget. Plain text remains available.';
      }, 10000);
    }, 350);
    return () => {
      clearTimeout(debounce);
      clearTimeout(deadline);
      worker?.terminate();
    };
  });
  onDestroy(() => worker?.terminate());
  function jump(line: number, column: number) {
    if (!editor) return;
    const p =
      source
        .split('\n')
        .slice(0, line - 1)
        .reduce((n, s) => n + s.length + 1, 0) +
      column -
      1;
    editor.focus();
    editor.setSelectionRange(p, p);
  }
</script>

<div class="code-studio" class:paper={theme === 'paper'} class:midnight={theme === 'midnight'}>
  <div class="code-toolbar">
    <span class="file-dot"></span><strong>{filename}</strong><span class="language">
      {detected}
    </span>
    <label>
      Language <select bind:value={language}>
        <option value="auto">
          From extension
        </option>{#each ['plaintext', 'javascript', 'typescript', 'json', 'python', 'rust', 'go', 'java', 'c', 'cpp', 'csharp', 'css', 'xml', 'sql', 'bash', 'yaml', 'markdown', 'php', 'ruby', 'swift', 'kotlin', 'lua', 'powershell'] as value}<option
            {value}
          >
            {value}
          </option>{/each}
      </select>
    </label>
    <label>
      Theme <select bind:value={theme}>
        <option value="ink">Luma ink</option><option value="midnight">Midnight</option><option
          value="paper"
        >
          Paper
        </option>
      </select>
    </label>
    <label>
      Size <select bind:value={font}>
        {#each [12, 14, 16, 18] as n}<option value={n}>{n}px</option>{/each}
      </select>
    </label>
    <label class="wrap"><input type="checkbox" bind:checked={wrap} /> Wrap</label>
    <button
      onclick={async () => {
        try {
          await copy(source);
          message = 'Copied code';
        } catch {
          message = 'Clipboard unavailable';
        }
      }}
    >
      Copy code
    </button>
  </div>
  <div class="panes" class:readonly style:--code-size={`${font}px`}>
    {#if !readonly}<div class="editor-pane">
        <div class="pane-label">SOURCE <span>Never executed</span></div>
        <textarea
          bind:this={editor}
          bind:value={source}
          aria-label="Code source"
          spellcheck="false"
          autocapitalize="off"
          autocomplete="off"
          wrap={wrap ? 'soft' : 'off'}></textarea>
      </div>{/if}
    <div class="preview-pane">
      <div class="pane-label">HIGHLIGHTED PREVIEW <span>{lines} lines</span></div>
      <div class="code-scroll" class:wrapped={wrap}>
        <pre class="numbers" aria-hidden="true">{Array.from(
            { length: Math.min(lines, 20000) },
            (_, i) => i + 1
          ).join('\n')}</pre>
        <pre class="highlight"><code
            >{#if html}{@html html}{:else}{source}{/if}</code
          ></pre>
      </div>
    </div>
  </div>
  <div class="diagnostics" aria-live="polite">
    <strong>
      {diagnostics.length
        ? `${diagnostics.length} syntax issue${diagnostics.length === 1 ? '' : 's'}`
        : 'Syntax notes'}
    </strong><span>{checked}</span>{#each diagnostics as d}<button
        class="diagnostic"
        onclick={() => jump(d.line, d.column)}
      >
        Line {d.line}:{d.column} — {d.message}
      </button>{/each}<span>{message}</span>
  </div>
</div>

<style>
  .code-studio {
    --code-bg: #17151f;
    --code-fg: #e4deef;
    --code-muted: #aaa2b9;
    --code-border: #383241;
    --code-accent: var(--accent, #c5b1ff);
    --code-string: #ace1b4;
    --code-number: #f4c48d;
    background: var(--code-bg);
    color: var(--code-fg);
    border: 1px solid var(--code-border);
    border-radius: 18px;
    overflow: hidden;
  }
  .midnight {
    --code-bg: #081a26;
    --code-fg: #d1e8ef;
    --code-border: #284250;
    --code-accent: #80d6f3;
  }
  .paper {
    --code-bg: #faf8f3;
    --code-fg: #302d39;
    --code-muted: #686273;
    --code-border: #d4d0db;
    --code-accent: #6742a5;
    --code-string: #27633c;
    --code-number: #9a4300;
  }
  .code-toolbar {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    padding: 16px;
    border-bottom: 1px solid var(--code-border);
    font-size: 12px;
  }
  .code-toolbar strong {
    overflow-wrap: anywhere;
  }
  .file-dot {
    height: 8px;
    width: 8px;
    border-radius: 50%;
    background: var(--code-accent);
  }
  .language {
    color: var(--code-muted);
    margin-right: auto;
  }
  .code-toolbar label {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .code-toolbar select,
  .code-toolbar button {
    background: var(--code-bg);
    color: var(--code-fg);
    border: 1px solid var(--code-border);
    border-radius: 6px;
    padding: 6px;
  }
  .wrap input {
    accent-color: var(--code-accent);
  }
  .panes {
    display: grid;
    grid-template-columns: 1fr 1fr;
    min-width: 0;
  }
  .panes.readonly {
    grid-template-columns: 1fr;
  }
  .editor-pane,
  .preview-pane {
    min-width: 0;
  }
  .editor-pane {
    border-right: 1px solid var(--code-border);
  }
  .pane-label {
    padding: 12px 18px;
    font-size: 10px;
    letter-spacing: 0.12em;
    color: var(--code-muted);
    display: flex;
    justify-content: space-between;
  }
  .pane-label span {
    letter-spacing: 0;
  }
  textarea {
    display: block;
    resize: vertical;
    width: 100%;
    min-height: 340px;
    height: 440px;
    padding: 12px 18px;
    border: 0;
    background: var(--code-bg);
    color: var(--code-fg);
    font:
      var(--code-size)/1.65 Consolas,
      monospace;
    tab-size: 2;
    border-radius: 0;
    box-sizing: border-box;
  }
  textarea:focus-visible {
    outline: 2px solid var(--code-accent);
    outline-offset: -3px;
  }
  .code-scroll {
    display: flex;
    overflow: auto;
    height: 440px;
    padding: 12px 0;
    box-sizing: border-box;
  }
  .highlight,
  .numbers {
    background: transparent;
    border: 0;
    border-radius: 0;
    margin: 0;
    font:
      var(--code-size)/1.65 Consolas,
      monospace;
    tab-size: 2;
  }
  .numbers {
    color: var(--code-muted);
    padding: 0 14px;
    user-select: none;
    text-align: right;
    border-right: 1px solid var(--code-border);
  }
  .highlight {
    padding: 0 18px;
    flex: 1;
    min-width: 0;
  }
  .wrapped .highlight {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .wrapped .numbers {
    display: none;
  }
  .diagnostics {
    border-top: 1px solid var(--code-border);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 12px;
    color: var(--code-muted);
  }
  .diagnostics strong {
    color: var(--code-fg);
  }
  .diagnostic {
    color: var(--code-fg);
    background: transparent;
    border: 0;
    text-align: left;
    cursor: pointer;
  }
  .highlight :global(.hljs-keyword),
  .highlight :global(.hljs-title) {
    color: var(--code-accent);
  }
  .highlight :global(.hljs-string),
  .highlight :global(.hljs-attr) {
    color: var(--code-string);
  }
  .highlight :global(.hljs-number),
  .highlight :global(.hljs-literal) {
    color: var(--code-number);
  }
  .highlight :global(.hljs-comment) {
    color: var(--code-muted);
    font-style: italic;
  }
  @media (max-width: 800px) {
    .panes {
      grid-template-columns: 1fr;
    }
    .editor-pane {
      border-right: 0;
      border-bottom: 1px solid var(--code-border);
    }
    textarea,
    .code-scroll {
      height: 300px;
      min-height: 260px;
    }
  }
</style>
