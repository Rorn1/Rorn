import { useMemo, useState } from 'react';
import { Check, Copy, Download, Play, ShieldCheck } from 'lucide-react';
import { compileSource, formatHexRows } from '../rorn/compiler';
import type { CCheckResponse, RornSample } from '../types';

interface CompilerViewProps {
  source: string;
  sourceLabel: string;
  samples: RornSample[];
  onChangeSource: (next: string, label?: string) => void;
  onLoadRepoFile: (relPath: string) => Promise<void>;
}

type OutputTab = 'hex' | 'symbols' | 'c' | 'diagnostics';

function downloadBlob(data: BlobPart, filename: string, mime: string) {
  const blob = new Blob([data], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

export function CompilerView({
  source,
  sourceLabel,
  samples,
  onChangeSource,
  onLoadRepoFile,
}: CompilerViewProps) {
  const [stripDebug, setStripDebug] = useState(false);
  const [activeTab, setActiveTab] = useState<OutputTab>('hex');
  const [copiedC, setCopiedC] = useState(false);
  const [cCheck, setCCheck] = useState<CCheckResponse | null>(null);
  const [checkingC, setCheckingC] = useState(false);

  const result = useMemo(() => compileSource(source, stripDebug), [source, stripDebug]);
  const hexRows = useMemo(
    () => (result.ok ? formatHexRows(result.rirBytes, result.codeOffset) : []),
    [result],
  );

  const handleCheckC = async () => {
    if (!result.ok || !result.cCode) return;
    setCheckingC(true);
    setCCheck(null);
    try {
      const res = await fetch('/api/check-c', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code: result.cCode }),
      });
      const data = (await res.json()) as CCheckResponse;
      setCCheck(data);
      setActiveTab('c');
    } catch (err) {
      setCCheck({
        available: false,
        ok: false,
        exitCode: 1,
        output: err instanceof Error ? err.message : 'Request failed.',
        compiler: 'error',
      });
    } finally {
      setCheckingC(false);
    }
  };

  const handleCopyC = async () => {
    if (!result.cCode) return;
    await navigator.clipboard.writeText(result.cCode);
    setCopiedC(true);
    setTimeout(() => setCopiedC(false), 1600);
  };

  const handleLoadSample = async (sample: RornSample) => {
    setCCheck(null);
    if (sample.type === 'repo' && sample.path) {
      try {
        await onLoadRepoFile(sample.path);
      } catch {
        onChangeSource(sample.code, sample.label);
      }
    } else {
      onChangeSource(sample.code, sample.label);
    }
  };

  const activeRirSize = stripDebug ? result.rirStrippedBytes : result.rirDefaultBytes;
  const activeSample = samples.find((s) => s.label === sourceLabel);

  return (
    <div className="space-y-6">
      <div className="space-y-3 pb-5 border-b border-slate-200">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs font-medium text-slate-500 mr-1">Samples:</span>
            {samples.map((sample) => {
              const isActive = sourceLabel === sample.label;
              return (
                <button
                  key={sample.id}
                  type="button"
                  onClick={() => void handleLoadSample(sample)}
                  className={`px-3 py-1.5 text-xs font-medium border rounded-md whitespace-nowrap shrink-0 cursor-pointer transition-colors ${
                    isActive
                      ? 'bg-slate-900 text-white border-slate-900'
                      : 'text-slate-700 bg-white border-slate-200 hover:bg-slate-50 hover:text-slate-900'
                  }`}
                >
                  {sample.label}
                </button>
              );
            })}
          </div>

        <div className="flex items-center gap-3 flex-wrap">
          <div className="flex items-center p-1 bg-slate-200/70 rounded-lg" role="group" aria-label="IR debug mode">
            <button
              type="button"
              onClick={() => setStripDebug(false)}
              className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                !stripDebug ? 'bg-white text-slate-900 shadow-xs' : 'text-slate-600 hover:text-slate-900'
              }`}
            >
              Default IR
            </button>
            <button
              type="button"
              onClick={() => setStripDebug(true)}
              className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                stripDebug ? 'bg-white text-slate-900 shadow-xs' : 'text-slate-600 hover:text-slate-900'
              }`}
            >
              Strip debug
            </button>
          </div>

          <button
            type="button"
            onClick={() => void handleCheckC()}
            disabled={!result.ok || checkingC}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-medium text-slate-900 bg-white border border-slate-300 rounded-lg hover:bg-slate-50 disabled:opacity-50 disabled:cursor-not-allowed whitespace-nowrap shrink-0 cursor-pointer"
          >
            <ShieldCheck className="w-3.5 h-3.5" aria-hidden="true" />
            {checkingC ? 'Checking C...' : 'Check C syntax'}
          </button>

          <button
            type="button"
            onClick={() => downloadBlob(new Uint8Array(result.rirBytes), stripDebug ? 'out.stripped.rir' : 'out.rir', 'application/octet-stream')}
            disabled={!result.ok}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-medium text-white bg-teal-700 rounded-lg hover:bg-teal-800 disabled:opacity-50 disabled:cursor-not-allowed whitespace-nowrap shrink-0 cursor-pointer"
          >
            <Download className="w-3.5 h-3.5" aria-hidden="true" />
            Download .rir
          </button>
        </div>
        </div>
        {activeSample && (
          <p className="text-xs text-slate-500">{activeSample.summary}</p>
        )}
      </div>

      <div className="grid grid-cols-2 lg:grid-cols-4 gap-6">
        <div>
          <p className="text-xs text-slate-500">Source (.ror)</p>
          <p className="text-xl font-semibold font-mono tabular-nums text-slate-900 mt-0.5">{result.sourceBytes} B</p>
        </div>
        <div>
          <p className="text-xs text-slate-500">Binary IR ({stripDebug ? 'stripped' : 'default'})</p>
          <p className="text-xl font-semibold font-mono tabular-nums text-teal-700 mt-0.5">
            {result.ok ? `${activeRirSize} B` : '—'}
          </p>
        </div>
        <div>
          <p className="text-xs text-slate-500">Emitted C11</p>
          <p className="text-xl font-semibold font-mono tabular-nums text-slate-900 mt-0.5">
            {result.ok ? `${result.cBytes} B` : '—'}
          </p>
        </div>
        <div>
          <p className="text-xs text-slate-500">IR size delta</p>
          <p className="text-xl font-semibold font-mono tabular-nums text-slate-900 mt-0.5">
            {result.ok ? `${result.savedPct >= 0 ? '-' : '+'}${Math.abs(result.savedPct).toFixed(1)}%` : 'Error'}
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 xl:grid-cols-2 gap-6 items-stretch">
        <section className="bg-white border border-slate-200 rounded-lg overflow-hidden flex flex-col min-h-[460px]">
          <div className="px-4 py-3 border-b border-slate-200 flex items-center justify-between gap-4">
            <div className="min-w-0">
              <h2 className="text-sm font-semibold text-slate-900 truncate">{sourceLabel}</h2>
              <p className="text-xs text-slate-500 mt-0.5 tabular-nums">
                {result.tokenCount} tokens · {result.statementCount} statements · {source.split('\n').length} lines
              </p>
            </div>
            <span className={`text-xs font-medium inline-flex items-center gap-1 whitespace-nowrap shrink-0 ${result.ok ? 'text-emerald-700' : 'text-red-700'}`}>
              <Play className="w-3 h-3" aria-hidden="true" />
              {result.ok ? 'Parsed' : 'Error'}
            </span>
          </div>
          <textarea
            aria-label="Rorn source code editor"
            value={source}
            onChange={(e) => {
              setCCheck(null);
              onChangeSource(e.target.value, sourceLabel);
            }}
            spellCheck={false}
            className="code-editor flex-1 w-full p-4 bg-slate-950 text-slate-100 text-[13px] leading-6 resize-none focus:outline-none"
          />
        </section>

        <section className="bg-white border border-slate-200 rounded-lg overflow-hidden flex flex-col min-h-[460px]">
          <div className="px-4 py-2.5 border-b border-slate-200 flex items-center justify-between gap-3 flex-wrap">
            <div className="flex items-center gap-1" role="tablist" aria-label="Compiler output views">
              {([
                ['hex', 'Hex & layout'],
                ['symbols', `Symbols (${result.symbols.length})`],
                ['c', 'Generated C'],
                ['diagnostics', `Diagnostics (${result.diagnostics.length})`],
              ] as Array<[OutputTab, string]>).map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  role="tab"
                  aria-selected={activeTab === id}
                  onClick={() => setActiveTab(id)}
                  className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                    activeTab === id
                      ? 'bg-slate-900 text-white'
                      : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900'
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            {activeTab === 'c' && result.ok && (
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => void handleCopyC()}
                  className="inline-flex items-center gap-1 px-2.5 py-1 text-xs text-slate-600 hover:text-slate-900 whitespace-nowrap cursor-pointer"
                >
                  {copiedC ? <Check className="w-3.5 h-3.5 text-emerald-700" /> : <Copy className="w-3.5 h-3.5" />}
                  {copiedC ? 'Copied' : 'Copy'}
                </button>
                <button
                  type="button"
                  onClick={() => downloadBlob(result.cCode, 'out.c', 'text/plain;charset=utf-8')}
                  className="inline-flex items-center gap-1 px-2.5 py-1 text-xs text-teal-700 hover:text-teal-900 whitespace-nowrap cursor-pointer"
                >
                  <Download className="w-3.5 h-3.5" />
                  out.c
                </button>
              </div>
            )}
          </div>

          <div className="flex-1 overflow-auto bg-slate-950 text-slate-100 p-4 text-[13px] leading-6 font-mono">
            {!result.ok && activeTab !== 'diagnostics' ? (
              <div className="space-y-2 text-red-300">
                <p className="font-sans text-sm font-medium text-red-200">Compilation stopped</p>
                {result.diagnostics.map((d, idx) => (
                  <p key={idx} className="text-xs">
                    [{d.code}] {d.stage} at line {d.line}, col {d.col}: {d.message}
                  </p>
                ))}
              </div>
            ) : activeTab === 'hex' ? (
              <div className="space-y-4">
                <div className="font-sans flex flex-wrap items-center gap-4 text-xs text-slate-400 pb-3 border-b border-slate-800">
                  <span>
                    <span className="text-amber-300 font-medium">Header:</span> 8 B (RORI v1, flags {result.rirFlags})
                  </span>
                  <span>
                    <span className="text-teal-300 font-medium">Symbol table:</span> {Math.max(0, result.codeOffset - 8)} B
                  </span>
                  <span>
                    <span className="text-sky-300 font-medium">Instructions:</span> {result.codeBytes} B ({result.opCount} ops)
                  </span>
                </div>
                {hexRows.length === 0 ? (
                  <p className="text-slate-400 text-xs">No bytecode emitted.</p>
                ) : (
                  <div className="space-y-1 text-xs">
                    {hexRows.map((row) => (
                      <div key={row.offset} className="flex items-start gap-4 whitespace-pre">
                        <span className="text-slate-500 select-none">{row.offset}</span>
                        <span className="flex flex-wrap gap-1.5 min-w-[260px]">
                          {row.hex.map((cell, i) => (
                            <span
                              key={i}
                              className={
                                cell.region === 'header'
                                  ? 'text-amber-300'
                                  : cell.region === 'symbols'
                                    ? 'text-teal-300'
                                    : 'text-sky-300'
                              }
                            >
                              {cell.byte}
                            </span>
                          ))}
                        </span>
                        <span className="text-slate-400">{row.ascii}</span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            ) : activeTab === 'symbols' ? (
              result.symbols.length === 0 ? (
                <p className="text-slate-400 text-xs">Symbol table is empty.</p>
              ) : (
                <table className="w-full text-left text-xs">
                  <thead>
                    <tr className="text-slate-400 border-b border-slate-800">
                      <th className="py-1.5 pr-4 font-medium">Index</th>
                      <th className="py-1.5 pr-4 font-medium">Entry</th>
                      <th className="py-1.5 font-medium text-right">UTF-8 bytes</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-900">
                    {result.symbols.map((sym, idx) => (
                      <tr key={idx}>
                        <td className="py-1.5 pr-4 text-slate-500 tabular-nums">{idx}</td>
                        <td className="py-1.5 pr-4 text-teal-300">{JSON.stringify(sym)}</td>
                        <td className="py-1.5 text-slate-300 tabular-nums text-right">
                          {new TextEncoder().encode(sym).length}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )
            ) : activeTab === 'c' ? (
              <div className="space-y-4">
                <pre className="whitespace-pre text-xs leading-6 text-slate-100">{result.cCode}</pre>
                {cCheck && (
                  <div className="pt-3 border-t border-slate-800 text-xs space-y-1">
                    <p className={cCheck.ok ? 'text-emerald-300 font-medium' : 'text-amber-300 font-medium'}>
                      {cCheck.compiler} · exit {cCheck.exitCode}
                    </p>
                    <pre className="whitespace-pre-wrap text-slate-300">{cCheck.output}</pre>
                  </div>
                )}
              </div>
            ) : result.diagnostics.length === 0 ? (
              <p className="text-emerald-300 text-xs">No diagnostics. Lexer, parser, and IR encoding succeeded.</p>
            ) : (
              <div className="space-y-2 text-xs">
                {result.diagnostics.map((d, i) => (
                  <div key={i} className="pb-2 border-b border-slate-800">
                    <p className="text-red-300 font-medium">
                      {d.code} · {d.stage} · line {d.line}, col {d.col}
                    </p>
                    <p className="text-slate-200 mt-1">{d.message}</p>
                  </div>
                ))}
              </div>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
