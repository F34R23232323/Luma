import hljs from 'highlight.js';
import ts from 'typescript';
const aliases: Record<string, string> = {
  js: 'javascript',
  mjs: 'javascript',
  cjs: 'javascript',
  jsx: 'javascript',
  ts: 'typescript',
  tsx: 'typescript',
  py: 'python',
  rb: 'ruby',
  rs: 'rust',
  sh: 'bash',
  zsh: 'bash',
  cs: 'csharp',
  h: 'c',
  hpp: 'cpp',
  yml: 'yaml',
  md: 'markdown',
  html: 'xml',
  htm: 'xml',
  vue: 'xml',
  svelte: 'xml',
  ps1: 'powershell',
  kt: 'kotlin',
  tf: 'hcl',
  dockerfile: 'dockerfile'
};
self.onmessage = (
  event: MessageEvent<{ id: number; source: string; filename: string; language: string }>
) => {
  const { id, source, filename, language } = event.data;
  const extension = filename.toLowerCase().split('.').pop() || '';
  const detected = aliases[extension] || extension;
  const selected = language === 'auto' ? detected : language;
  const supported = !!hljs.getLanguage(selected);
  const html = supported
    ? hljs.highlight(source, { language: selected, ignoreIllegals: true }).value
    : source.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
  const diagnostics: { line: number; column: number; message: string }[] = [];
  let checked = 'No syntax checker for this language. Highlighting is not validation.';
  if (['javascript', 'typescript', 'json'].includes(selected)) {
    if (selected === 'json') {
      checked = 'JSON syntax checked.';
      try {
        JSON.parse(source);
      } catch (e) {
        const message = (e as Error).message;
        const position = Number(message.match(/position (\d+)/)?.[1] || 0);
        const before = source.slice(0, position).split('\n');
        diagnostics.push({ line: before.length, column: before.at(-1)!.length + 1, message });
      }
    } else {
      checked = 'Syntax only; types, imports and runtime behavior are not checked.';
      const kind =
        extension === 'tsx'
          ? ts.ScriptKind.TSX
          : extension === 'jsx'
            ? ts.ScriptKind.JSX
            : selected === 'typescript'
              ? ts.ScriptKind.TS
              : ts.ScriptKind.JS;
      const file = ts.createSourceFile(filename, source, ts.ScriptTarget.Latest, true, kind);
      const parsed = (file as ts.SourceFile & { parseDiagnostics: readonly ts.Diagnostic[] })
        .parseDiagnostics;
      for (const d of parsed.slice(0, 30)) {
        const p = file.getLineAndCharacterOfPosition(d.start || 0);
        diagnostics.push({
          line: p.line + 1,
          column: p.character + 1,
          message: ts.flattenDiagnosticMessageText(d.messageText, '\n')
        });
      }
    }
  }
  self.postMessage({
    id,
    html,
    language: supported ? selected : 'plain text',
    diagnostics,
    checked
  });
};
