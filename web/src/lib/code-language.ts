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

export function codeLanguage(filename: string, language: string) {
  const extension = filename.toLowerCase().split('.').pop() || '';
  return language === 'auto' ? aliases[extension] || extension : language;
}
