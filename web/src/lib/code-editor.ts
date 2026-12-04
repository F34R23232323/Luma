import { basicSetup } from 'codemirror';
import { Compartment, EditorState, StateEffect, StateField } from '@codemirror/state';
import { Decoration, EditorView, keymap, type DecorationSet } from '@codemirror/view';
import { indentWithTab, undo, redo } from '@codemirror/commands';
import {
  indentUnit,
  StreamLanguage,
  HighlightStyle,
  syntaxHighlighting
} from '@codemirror/language';
import { tags } from '@lezer/highlight';
import { openSearchPanel, gotoLine } from '@codemirror/search';
import { setDiagnostics, lintGutter } from '@codemirror/lint';
import { javascript } from '@codemirror/lang-javascript';
import { json } from '@codemirror/lang-json';

export interface CodeDiagnostic {
  line: number;
  column: number;
  message: string;
}
const tokens = StateEffect.define<DecorationSet>();
const highlighting = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(value, transaction) {
    value = value.map(transaction.changes);
    for (const effect of transaction.effects) if (effect.is(tokens)) value = effect.value;
    return value;
  },
  provide: (field) => EditorView.decorations.from(field)
});

export function createCodeEditor(
  parent: HTMLElement,
  source: string,
  readonly: boolean,
  onChange: (source: string) => void,
  onCursor: (line: number, column: number, selected: number) => void
) {
  const wrapping = new Compartment(),
    language = new Compartment();
  let languageRequest = 0;
  let disposed = false;
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc: source,
      extensions: [
        basicSetup,
        syntaxHighlighting(
          HighlightStyle.define([
            { tag: tags.keyword, color: 'var(--code-accent)' },
            {
              tag: [tags.name, tags.propertyName, tags.punctuation, tags.operator],
              color: 'var(--code-fg)'
            },
            {
              tag: [tags.typeName, tags.className, tags.string, tags.character],
              color: 'var(--code-string)'
            },
            { tag: [tags.number, tags.bool, tags.null], color: 'var(--code-number)' },
            { tag: tags.comment, color: 'var(--code-muted)', fontStyle: 'italic' },
            { tag: tags.invalid, color: 'var(--code-fg)', textDecoration: 'underline wavy #e8919b' }
          ])
        ),
        highlighting,
        lintGutter(),
        indentUnit.of('  '),
        keymap.of([indentWithTab]),
        wrapping.of(EditorView.lineWrapping),
        language.of([]),
        EditorState.readOnly.of(readonly),
        EditorView.editable.of(!readonly),
        EditorView.contentAttributes.of({
          'aria-label': readonly ? 'Shared code' : 'Code source',
          'aria-multiline': 'true',
          tabindex: '0',
          spellcheck: 'false'
        }),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) onChange(update.state.doc.toString());
          if (update.docChanged || update.selectionSet) {
            const selection = update.state.selection.main,
              line = update.state.doc.lineAt(selection.head);
            onCursor(line.number, selection.head - line.from + 1, selection.to - selection.from);
          }
        }),
        EditorView.theme({
          '&': {
            backgroundColor: 'var(--code-bg)',
            color: 'var(--code-fg)',
            fontSize: 'var(--code-size)'
          },
          '&.cm-focused': { outline: 'none' },
          '.cm-scroller': {
            fontFamily: 'Consolas, "Liberation Mono", monospace',
            lineHeight: '1.65',
            overflow: 'auto'
          },
          '.cm-content': { padding: '12px 0', caretColor: 'var(--code-accent)' },
          '.cm-line': { padding: '0 18px' },
          '.cm-gutters': {
            backgroundColor: 'var(--code-bg)',
            color: 'var(--code-muted)',
            borderRight: '1px solid var(--code-border)'
          },
          '.cm-lineNumbers .cm-gutterElement': { padding: '0 12px 0 16px', minWidth: '3em' },
          '.cm-activeLine, .cm-activeLineGutter': { backgroundColor: 'var(--code-active)' },
          '.cm-activeLineGutter': { color: 'var(--code-fg)' },
          '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--code-accent)' },
          '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection':
            { backgroundColor: 'var(--code-selection)' },
          '.cm-matchingBracket': {
            backgroundColor: 'var(--code-selection)',
            outline: '1px solid var(--code-accent)'
          },
          '.cm-panels, .cm-tooltip': {
            backgroundColor: 'var(--code-bg)',
            color: 'var(--code-fg)',
            borderColor: 'var(--code-border)'
          },
          '.cm-searchMatch': {
            backgroundColor: 'var(--code-selection)',
            outline: '1px solid var(--code-accent)'
          },
          '.cm-searchMatch-selected': { backgroundColor: 'var(--code-selection)' },
          '.cm-textfield, .cm-button': {
            background: 'var(--code-bg)',
            color: 'var(--code-fg)',
            border: '1px solid var(--code-border)'
          },
          '.cm-foldPlaceholder': {
            backgroundColor: 'var(--code-active)',
            color: 'var(--code-accent)',
            borderColor: 'var(--code-border)'
          }
        })
      ]
    })
  });
  // A responsive shell can resize immediately after an editor update, inside
  // CodeMirror's internal resize debounce. Always remeasure our host width.
  const resize = new ResizeObserver(() => view.requestMeasure());
  resize.observe(parent);
  async function setLanguage(name: string, filename: string) {
    const ticket = ++languageRequest;
    let extension: import('@codemirror/state').Extension = [];
    if (name === 'javascript' || name === 'typescript')
      extension = javascript({
        typescript: name === 'typescript',
        jsx: /\.[jt]sx$/i.test(filename)
      });
    else if (name === 'json') extension = json();
    else {
      // These modes provide immediate indentation/highlighting between worker updates.
      const loaders: Record<
        string,
        () => Promise<import('@codemirror/language').StreamParser<unknown>>
      > = {
        python: () => import('@codemirror/legacy-modes/mode/python').then((m) => m.python),
        rust: () => import('@codemirror/legacy-modes/mode/rust').then((m) => m.rust),
        go: () => import('@codemirror/legacy-modes/mode/go').then((m) => m.go),
        css: () => import('@codemirror/legacy-modes/mode/css').then((m) => m.css),
        xml: () => import('@codemirror/legacy-modes/mode/xml').then((m) => m.xml),
        bash: () => import('@codemirror/legacy-modes/mode/shell').then((m) => m.shell),
        yaml: () => import('@codemirror/legacy-modes/mode/yaml').then((m) => m.yaml),
        c: () => import('@codemirror/legacy-modes/mode/clike').then((m) => m.c),
        cpp: () => import('@codemirror/legacy-modes/mode/clike').then((m) => m.cpp),
        csharp: () => import('@codemirror/legacy-modes/mode/clike').then((m) => m.csharp),
        java: () => import('@codemirror/legacy-modes/mode/clike').then((m) => m.java)
      };
      if (loaders[name]) {
        try {
          extension = StreamLanguage.define(await loaders[name]());
        } catch {
          /* Worker highlighting still works offline if this optional mode fails. */
        }
      }
    }
    if (!disposed && ticket === languageRequest)
      view.dispatch({ effects: language.reconfigure(extension) });
  }
  function position(line: number, column: number) {
    const found = view.state.doc.line(Math.max(1, Math.min(view.state.doc.lines, line)));
    return Math.min(found.to, found.from + Math.max(0, column - 1));
  }
  return {
    view,
    setLanguage,
    setSource(value: string) {
      if (value.replace(/\r\n?/g, '\n') !== view.state.doc.toString())
        view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } });
    },
    setWrap(wrap: boolean) {
      view.dispatch({ effects: wrapping.reconfigure(wrap ? EditorView.lineWrapping : []) });
    },
    highlight(html: string) {
      // Only worker-generated, escaped Highlight.js markup reaches this detached template.
      // CodeMirror receives text ranges/classes, never executable markup or HTML nodes.
      const template = document.createElement('template');
      template.innerHTML = html;
      if (template.content.textContent !== view.state.doc.toString()) return;
      const ranges: import('@codemirror/state').Range<Decoration>[] = [];
      let offset = 0;
      function walk(node: Node, classes: string[]) {
        if (node.nodeType === Node.TEXT_NODE) {
          const end = offset + (node.textContent?.length || 0);
          if (end > offset && classes.length && ranges.length < 50000)
            ranges.push(Decoration.mark({ class: classes.join(' ') }).range(offset, end));
          offset = end;
          return;
        }
        const next =
          node instanceof HTMLElement ? [...classes, ...Array.from(node.classList)] : classes;
        for (const child of node.childNodes) walk(child, next);
      }
      walk(template.content, []);
      view.dispatch({ effects: tokens.of(Decoration.set(ranges)) });
      view.requestMeasure();
    },
    diagnostics(items: CodeDiagnostic[]) {
      view.dispatch(
        setDiagnostics(
          view.state,
          items.map((d) => {
            const from = position(d.line, d.column);
            return {
              from,
              to: Math.min(view.state.doc.length, from + 1),
              severity: 'error' as const,
              message: d.message
            };
          })
        )
      );
    },
    jump(line: number, column: number) {
      const anchor = position(line, column);
      view.dispatch({
        selection: { anchor },
        effects: EditorView.scrollIntoView(anchor, { y: 'center' })
      });
      view.focus();
    },
    find: () => openSearchPanel(view),
    goto: () => gotoLine(view),
    undo: () => {
      undo(view);
      view.focus();
    },
    redo: () => {
      redo(view);
      view.focus();
    },
    destroy: () => {
      disposed = true;
      resize.disconnect();
      view.destroy();
    }
  };
}
export type CodeEditor = ReturnType<typeof createCodeEditor>;
