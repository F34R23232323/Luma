<script lang="ts">
  import { onMount } from 'svelte';
  import { copy } from './types.ts';
  import { codeLanguage } from './code-language.ts';
  import type { CodeEditor } from './code-editor.ts';
  import { Code2, Search, Undo2, Redo2, Copy, ChevronRight, CircleAlert } from 'lucide-svelte';
  let {
    source = $bindable(''),
    filename = 'paste.ts',
    readonly = false
  }: { source?: string; filename?: string; readonly?: boolean } = $props();
  let language = $state('auto'),
    theme = $state('ink'),
    wrap = $state(true),
    font = $state(14);
  let html = $state(''),
    detected = $state('plain text'),
    checked = $state('Preparing syntax tools…');
  let diagnostics = $state<{ line: number; column: number; message: string }[]>([]);
  let message = $state(''),
    loadError = $state('');
  let host: HTMLDivElement;
  let editor = $state.raw<CodeEditor>();
  let cursor = $state({ line: 1, column: 1, selected: 0 });
  let worker: Worker | undefined;
  let serial = 0;
  const size = $derived(new TextEncoder().encode(source).length);
  const lines = $derived(source.split('\n').length);
  const selectedLanguage = $derived(codeLanguage(filename, language));
  onMount(() => {
    let alive = true;
    import('./code-editor.ts')
      .then(({ createCodeEditor }) => {
        if (!alive) return;
        editor = createCodeEditor(
          host,
          source,
          readonly,
          (value) => (source = value),
          (line, column, selected) => (cursor = { line, column, selected })
        );
      })
      .catch(() => (loadError = 'The editor could not load. Your code is still available below.'));
    return () => {
      alive = false;
      editor?.destroy();
      worker?.terminate();
    };
  });
  $effect(() => editor?.setSource(source));
  $effect(() => editor?.setWrap(wrap));
  $effect(() => {
    void font;
    editor?.view.requestMeasure();
  });
  $effect(() => {
    void editor?.setLanguage(selectedLanguage, filename);
  });
  $effect(() => {
    if (html) editor?.highlight(html);
  });
  $effect(() => editor?.diagnostics(diagnostics));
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
</script>

<div
  class="code-studio"
  class:paper={theme === 'paper'}
  class:midnight={theme === 'midnight'}
  style:--code-size={`${font}px`}
>
  <div class="editor-titlebar">
    <div class="file-tab">
      <Code2 size={15} /><strong>{filename}</strong><span
        class="file-dot"
        title={readonly ? 'Read-only file' : 'Editable draft'}
      ></span>
    </div>
    <span class="editor-mode">{readonly ? 'READ ONLY' : 'CODE STUDIO'}</span>
  </div>
  <div class="code-toolbar">
    <label>
      Language <select aria-label="Language" bind:value={language}>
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
      Theme <select aria-label="Theme" bind:value={theme}>
        <option value="ink">Luma ink</option><option value="midnight">Midnight</option><option
          value="paper"
        >
          Paper
        </option>
      </select>
    </label>
    <label>
      Size <select aria-label="Size" bind:value={font}>
        {#each [12, 14, 16, 18] as n}<option value={n}>{n}px</option>{/each}
      </select>
    </label>
    <label class="wrap"><input type="checkbox" bind:checked={wrap} /> Wrap</label>
    <div class="editor-actions">
      {#if !readonly}<button
          aria-label="Undo edit"
          title="Undo (Ctrl/Cmd+Z)"
          disabled={!editor}
          onclick={() => editor?.undo()}
        >
          <Undo2 size={15} />
        </button><button
          aria-label="Redo edit"
          title="Redo (Ctrl/Cmd+Shift+Z)"
          disabled={!editor}
          onclick={() => editor?.redo()}
        >
          <Redo2 size={15} />
        </button>{/if}
      <button
        aria-label="Find in code"
        title="Find (Ctrl/Cmd+F)"
        disabled={!editor}
        onclick={() => editor?.find()}
      >
        <Search size={15} />
      </button>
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
        <Copy size={14} /> Copy code
      </button>
    </div>
  </div>
  <div class="breadcrumbs">
    <span>{readonly ? 'Shared files' : 'Drafts'}</span><ChevronRight size={12} /><span>
      {filename}
    </span><span class="execution-note">Never executed</span>
  </div>
  <div class="editor-surface highlight" bind:this={host}></div>
  {#if !editor}{#if loadError}<p role="alert">{loadError}</p>{:else}<p role="status">
        Loading editor…
      </p>{/if}{#if readonly}<pre class="fallback">{source}</pre>{:else}<textarea
        class="fallback"
        aria-label="Code source"
        bind:value={source}
        spellcheck="false"></textarea>{/if}{/if}
  <div class="editor-status">
    <button
      class="cursor-position"
      disabled={!editor}
      onclick={() => editor?.goto()}
      title="Go to line"
    >
      Ln {cursor.line}, Col {cursor.column}{cursor.selected ? ` (${cursor.selected} selected)` : ''}
    </button><span>{lines} {lines === 1 ? 'line' : 'lines'}</span><span class="encoding">
      Spaces: 2
    </span><span class="encoding">UTF-8</span><span class="language">{detected}</span>
  </div>
  <div class="diagnostics" aria-live="polite">
    <div class="problems-heading">
      <CircleAlert size={14} /><strong>PROBLEMS</strong><span class="problem-count">
        {diagnostics.length}
      </span><span>{checked}</span>
    </div>
    {#each diagnostics as d}<button
        class="diagnostic"
        onclick={() => editor?.jump(d.line, d.column)}
      >
        Line {d.line}:{d.column} — {d.message}
      </button>{/each}{#if message}<span>{message}</span>{/if}
  </div>
  {#if !readonly}<div class="keyboard-hint">
      Tab to indent · Shift+Tab to outdent · Esc, then Tab to leave the editor · Ctrl/Cmd+F to find
    </div>{/if}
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
    --code-active: #ffffff08;
    --code-selection: #8874bb45;
    background: var(--code-bg);
    color: var(--code-fg);
    border: 1px solid var(--code-border);
    border-radius: 12px;
    overflow: hidden;
    min-width: 0;
  }
  .midnight {
    --code-bg: #101820;
    --code-fg: #d1e8ef;
    --code-border: #284250;
    --code-accent: #80d6f3;
    --code-selection: #3986a345;
  }
  .paper {
    --code-bg: #faf8f3;
    --code-fg: #302d39;
    --code-muted: #686273;
    --code-border: #d4d0db;
    --code-accent: #6742a5;
    --code-string: #27633c;
    --code-number: #9a4300;
    --code-active: #44325e08;
    --code-selection: #9473b435;
  }
  .editor-titlebar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--code-active);
    border-bottom: 1px solid var(--code-border);
  }
  .file-tab {
    display: flex;
    align-items: center;
    gap: 10px;
    border-top: 2px solid var(--code-accent);
    border-right: 1px solid var(--code-border);
    padding: 13px 18px;
    background: var(--code-bg);
    font-size: 12px;
    min-width: 0;
  }
  .file-tab strong {
    overflow-wrap: anywhere;
  }
  .file-tab :global(svg) {
    color: var(--code-accent);
    flex-shrink: 0;
  }
  .file-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--code-muted);
    flex-shrink: 0;
  }
  .editor-mode {
    font-size: 9px;
    letter-spacing: 0.16em;
    color: var(--code-muted);
    padding: 0 18px;
    white-space: nowrap;
  }
  .code-toolbar {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    padding: 10px 14px;
    font-size: 11px;
    border-bottom: 1px solid var(--code-border);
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
    border-radius: 5px;
    padding: 6px;
    font-size: 11px;
    cursor: pointer;
  }
  .wrap input {
    accent-color: var(--code-accent);
  }
  .editor-actions {
    margin-left: auto;
    display: flex;
    gap: 5px;
  }
  .editor-actions button {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .breadcrumbs {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 18px;
    font-size: 11px;
    color: var(--code-muted);
    overflow-wrap: anywhere;
  }
  .execution-note {
    margin-left: auto;
    white-space: nowrap;
    font-size: 10px;
  }
  .editor-surface {
    min-width: 0;
  }
  .editor-surface :global(.cm-editor) {
    height: 480px;
  }
  .editor-surface :global(.cm-scroller) {
    overscroll-behavior: contain;
  }
  .editor-surface :global(.cm-gutters) {
    user-select: none;
  }
  .editor-surface :global(.cm-panels) {
    font-size: 12px;
  }
  .editor-surface :global(.cm-tooltip) {
    max-width: min(450px, 85vw);
    font-size: 12px;
  }
  .editor-surface :global(.cm-search) {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    padding: 12px 30px 12px 12px;
  }
  .editor-surface :global(.cm-search label) {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .editor-surface :global(.cm-search input) {
    max-width: 100%;
    min-width: 0;
  }
  .editor-surface :global(.cm-search button) {
    cursor: pointer;
  }
  .editor-surface :global(.cm-textfield) {
    border-radius: 4px;
    padding: 5px;
  }
  .editor-surface :global(.cm-button) {
    border-radius: 4px;
    padding: 4px 8px;
  }
  .editor-surface :global(.cm-line)::selection {
    background: var(--code-selection);
  }
  .editor-status {
    display: flex;
    align-items: center;
    gap: 18px;
    flex-wrap: wrap;
    padding: 7px 14px;
    background: var(--code-active);
    border-top: 1px solid var(--code-border);
    font-size: 11px;
    color: var(--code-muted);
  }
  .cursor-position {
    background: transparent;
    color: var(--code-fg);
    padding: 0;
    border: 0;
    cursor: pointer;
    font: inherit;
  }
  .language {
    margin-left: auto;
  }
  .diagnostics {
    border-top: 1px solid var(--code-border);
    padding: 14px 18px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: 12px;
    color: var(--code-muted);
  }
  .problems-heading {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .problems-heading strong {
    font-size: 10px;
    letter-spacing: 0.12em;
    color: var(--code-fg);
  }
  .problem-count {
    border-radius: 5px;
    background: var(--code-active);
    padding: 2px 7px;
  }
  .diagnostic {
    color: var(--code-fg);
    background: transparent;
    border: 0;
    text-align: left;
    cursor: pointer;
  }
  .keyboard-hint {
    padding: 0 18px 12px;
    font-size: 10px;
    line-height: 1.7;
    color: var(--code-muted);
  }
  .fallback {
    display: block;
    margin: 0;
    width: 100%;
    min-height: 280px;
    background: var(--code-bg);
    color: var(--code-fg);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font:
      var(--code-size)/1.65 Consolas,
      monospace;
    padding: 16px;
    box-sizing: border-box;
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
  @media (max-width: 600px) {
    .editor-mode,
    .execution-note,
    .encoding {
      display: none;
    }
    .editor-actions {
      margin-left: 0;
    }
    .code-toolbar {
      gap: 10px;
    }
    .editor-surface :global(.cm-editor) {
      height: 420px;
    }
    .editor-status {
      gap: 12px;
    }
    .keyboard-hint {
      font-size: 10px;
    }
  }
</style>
