import { useMemo, useState } from 'react';
import { Check, Code2, Copy, Search, WrapText, X } from 'lucide-react';
import type { FileCategory, FileContentResponse, WorkspaceFileEntry } from '../types';

interface FilesViewProps {
  files: WorkspaceFileEntry[];
  selectedFile: FileContentResponse | null;
  loadingFile: boolean;
  onSelectFile: (relPath: string) => void;
  onOpenInCompiler: (content: string, relPath: string) => void;
}

const CATEGORIES: Array<{ id: 'all' | FileCategory; label: string }> = [
  { id: 'all', label: 'All' },
  { id: 'source', label: '.ror' },
  { id: 'code', label: 'Code' },
  { id: 'spec', label: 'Specs' },
  { id: 'script', label: 'Scripts' },
  { id: 'config', label: 'Config' },
  { id: 'doc', label: 'Docs' },
];

function detectLang(filePath: string): string {
  const ext = filePath.split('.').pop()?.toLowerCase() ?? '';
  const map: Record<string, string> = {
    ror: 'Rorn',
    rs: 'Rust',
    c: 'C',
    h: 'C Header',
    py: 'Python',
    js: 'JavaScript',
    kt: 'Kotlin',
    swift: 'Swift',
    sh: 'Shell',
    json: 'JSON',
    yml: 'YAML',
    yaml: 'YAML',
    toml: 'TOML',
    ebnf: 'EBNF',
    wit: 'WIT',
    md: 'Markdown',
    txt: 'Text',
  };
  return map[ext] ?? ext.toUpperCase();
}

export function FilesView({
  files,
  selectedFile,
  loadingFile,
  onSelectFile,
  onOpenInCompiler,
}: FilesViewProps) {
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState<'all' | FileCategory>('all');
  const [copied, setCopied] = useState(false);
  const [codeQuery, setCodeQuery] = useState('');
  const [wrapLines, setWrapLines] = useState(false);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return files.filter((file) => {
      if (category === 'config') {
        if (file.category !== 'config' && file.category !== 'schema') return false;
      } else if (category !== 'all' && file.category !== category) {
        return false;
      }
      if (q && !file.path.toLowerCase().includes(q)) return false;
      return true;
    });
  }, [files, query, category]);

  const handleCopy = async () => {
    if (!selectedFile) return;
    await navigator.clipboard.writeText(selectedFile.content);
    setCopied(true);
    setTimeout(() => setCopied(false), 1600);
  };

  const lines = useMemo(
    () => (selectedFile ? selectedFile.content.split('\n') : []),
    [selectedFile],
  );
  const normalizedCodeQuery = codeQuery.trim().toLowerCase();
  const matchCount = useMemo(() => {
    if (!normalizedCodeQuery) return 0;
    return lines.reduce(
      (count, line) => count + (line.toLowerCase().includes(normalizedCodeQuery) ? 1 : 0),
      0,
    );
  }, [lines, normalizedCodeQuery]);

  return (
    <div className="grid grid-cols-1 lg:grid-cols-[340px_1fr] gap-6 items-start">
      <section className="bg-white border border-slate-200 rounded-lg overflow-hidden">
        <div className="p-4 border-b border-slate-200 space-y-3">
          <div className="relative">
            <Search className="w-4 h-4 text-slate-400 absolute left-3 top-1/2 -translate-y-1/2" aria-hidden="true" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Filter files in rorn/"
              aria-label="Filter files in rorn/"
              className="w-full pl-9 pr-3 py-2 text-sm bg-slate-50 border border-slate-200 rounded-lg text-slate-900 placeholder:text-slate-400 focus:outline-none focus:ring-2 focus:ring-teal-700"
            />
          </div>

          <div className="flex items-center gap-1 overflow-x-auto" role="group" aria-label="File category filter">
            {CATEGORIES.map((cat) => (
              <button
                key={cat.id}
                type="button"
                onClick={() => setCategory(cat.id)}
                className={`px-2 py-1 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                  category === cat.id
                    ? 'bg-slate-900 text-white'
                    : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900'
                }`}
              >
                {cat.label}
              </button>
            ))}
          </div>
        </div>

        <div className="max-h-[600px] overflow-y-auto divide-y divide-slate-100">
          {filtered.length === 0 ? (
            <div className="p-6 text-center text-xs text-slate-500">
              No matching files found.
            </div>
          ) : (
            filtered.map((file) => {
              const active = selectedFile?.path === file.path;
              return (
                <button
                  key={file.path}
                  type="button"
                  onClick={() => onSelectFile(file.path)}
                  className={`w-full text-left px-4 py-2.5 flex items-center justify-between gap-3 transition-colors cursor-pointer ${
                    active ? 'bg-teal-50 text-teal-950' : 'hover:bg-slate-50 text-slate-800'
                  }`}
                >
                  <span className="font-mono text-xs truncate min-w-0">{file.path}</span>
                  <span
                    className={`font-mono text-[11px] tabular-nums whitespace-nowrap shrink-0 ${
                      file.isEmpty ? 'text-amber-700 font-medium' : 'text-slate-500'
                    }`}
                  >
                    {file.isEmpty ? '0 B' : `${file.bytes} B`}
                  </span>
                </button>
              );
            })
          )}
        </div>
      </section>

      <section className="bg-white border border-slate-200 rounded-lg overflow-hidden min-h-[520px] flex flex-col">
        {loadingFile ? (
          <div className="p-8 text-sm text-slate-500">Loading file contents...</div>
        ) : !selectedFile ? (
          <div className="p-8 text-sm text-slate-500">
            Select a spec, schema, script, or .ror file from the left panel to inspect it.
          </div>
        ) : (
          <>
            <div className="px-5 py-3.5 border-b border-slate-200 flex items-center justify-between gap-4 flex-wrap">
              <div className="min-w-0">
                <h2 className="font-mono text-sm font-medium text-slate-900 truncate">rorn/{selectedFile.path}</h2>
                <p className="text-xs text-slate-500 mt-0.5 tabular-nums">
                  {detectLang(selectedFile.path)} · {selectedFile.bytes} B · {selectedFile.lines} lines
                  {selectedFile.isEmpty ? ' · Empty file on disk' : ''}
                </p>
              </div>
              <div className="flex items-center gap-2 shrink-0 flex-wrap">
                {!selectedFile.isEmpty && (
                  <div className="relative flex items-center">
                    <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 pointer-events-none" aria-hidden="true" />
                    <input
                      type="text"
                      value={codeQuery}
                      onChange={(e) => setCodeQuery(e.target.value)}
                      placeholder="Find in file"
                      aria-label="Find in file"
                      className="w-40 pl-7 pr-7 py-1.5 text-xs bg-slate-50 border border-slate-200 rounded-lg text-slate-900 placeholder:text-slate-400 focus:outline-none focus:ring-2 focus:ring-teal-700"
                    />
                    {codeQuery && (
                      <button
                        type="button"
                        onClick={() => setCodeQuery('')}
                        aria-label="Clear find query"
                        className="absolute right-2 text-slate-400 hover:text-slate-700 cursor-pointer"
                      >
                        <X className="w-3.5 h-3.5" />
                      </button>
                    )}
                  </div>
                )}
                {normalizedCodeQuery && (
                  <span className="text-xs font-mono tabular-nums text-teal-700 whitespace-nowrap">
                    {matchCount} {matchCount === 1 ? 'line' : 'lines'}
                  </span>
                )}
                {!selectedFile.isEmpty && (
                  <button
                    type="button"
                    onClick={() => setWrapLines((v) => !v)}
                    className={`inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-medium border rounded-lg whitespace-nowrap cursor-pointer ${
                      wrapLines
                        ? 'bg-slate-900 text-white border-slate-900'
                        : 'text-slate-700 bg-white border-slate-200 hover:bg-slate-50'
                    }`}
                  >
                    <WrapText className="w-3.5 h-3.5" aria-hidden="true" />
                    Wrap
                  </button>
                )}
                {selectedFile.path.endsWith('.ror') && !selectedFile.isEmpty && (
                  <button
                    type="button"
                    onClick={() => onOpenInCompiler(selectedFile.content, selectedFile.path)}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-white bg-teal-700 rounded-lg hover:bg-teal-800 whitespace-nowrap cursor-pointer"
                  >
                    <Code2 className="w-3.5 h-3.5" aria-hidden="true" />
                    Open in compiler
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => void handleCopy()}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium text-slate-700 bg-white border border-slate-200 rounded-lg hover:bg-slate-50 whitespace-nowrap cursor-pointer"
                >
                  {copied ? <Check className="w-3.5 h-3.5 text-emerald-700" /> : <Copy className="w-3.5 h-3.5" />}
                  {copied ? 'Copied' : 'Copy'}
                </button>
              </div>
            </div>

            {selectedFile.isEmpty ? (
              <div className="p-8 text-sm text-amber-800 bg-amber-50 flex-1">
                This file currently contains 0 bytes on disk. Restore its contents before running strict Phase 4, Phase 6, or E2E verification.
              </div>
            ) : (
              <div className="flex-1 overflow-auto bg-slate-950 text-slate-100 p-4 font-mono text-xs leading-6 max-h-[640px]">
                <table className="w-full border-collapse">
                  <tbody>
                    {lines.map((line, i) => {
                      const isMatch = Boolean(
                        normalizedCodeQuery && line.toLowerCase().includes(normalizedCodeQuery),
                      );
                      return (
                        <tr key={i} className={isMatch ? 'bg-teal-950/70' : undefined}>
                          <td className="pr-4 text-right text-slate-500 select-none align-top tabular-nums w-10">
                            {i + 1}
                          </td>
                          <td
                            className={`${wrapLines ? 'whitespace-pre-wrap break-words' : 'whitespace-pre'} ${
                              isMatch ? 'text-teal-200' : 'text-slate-100'
                            }`}
                          >
                            {line || ' '}
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </>
        )}
      </section>
    </div>
  );
}
