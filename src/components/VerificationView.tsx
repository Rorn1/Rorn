import { useMemo, useState } from 'react';
import { CheckCircle2, Play, Trash2, XCircle } from 'lucide-react';
import type { VerificationRunResult, VerificationScriptDef } from '../types';

interface VerificationViewProps {
  scripts: VerificationScriptDef[];
  results: Record<string, VerificationRunResult>;
  runningId: string | null;
  runningBatch: boolean;
  onRunScript: (id: string) => Promise<void>;
  onRunCoreSuite: () => Promise<void>;
  onClearHistory: () => void;
}

export function VerificationView({
  scripts,
  results,
  runningId,
  runningBatch,
  onRunScript,
  onRunCoreSuite,
  onClearHistory,
}: VerificationViewProps) {
  const [filter, setFilter] = useState<'All' | 'Core' | 'Quality' | 'Phase'>('All');
  const [selectedId, setSelectedId] = useState<string>('freeze_check');

  const filtered = useMemo(
    () => (filter === 'All' ? scripts : scripts.filter((s) => s.category === filter)),
    [scripts, filter],
  );

  const activeResult = results[selectedId] || null;
  const activeDef = scripts.find((s) => s.id === selectedId) || null;
  const runCount = Object.keys(results).length;
  const passCount = Object.values(results).filter((r) => r.ok).length;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4 pb-5 border-b border-slate-200">
        <div className="flex items-center gap-1 p-1 bg-slate-200/70 rounded-lg" role="group" aria-label="Filter verification scripts">
          {(['All', 'Core', 'Quality', 'Phase'] as const).map((cat) => (
            <button
              key={cat}
              type="button"
              onClick={() => setFilter(cat)}
              className={`px-3 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap shrink-0 cursor-pointer ${
                filter === cat ? 'bg-white text-slate-900 shadow-xs' : 'text-slate-600 hover:text-slate-900'
              }`}
            >
              {cat}
            </button>
          ))}
        </div>

        <div className="flex items-center gap-3">
          {runCount > 0 && (
            <span className="text-xs text-slate-600 tabular-nums">
              {passCount} / {runCount} passed
            </span>
          )}
          {runCount > 0 && (
            <button
              type="button"
              onClick={onClearHistory}
              disabled={runningBatch || runningId !== null}
              className="inline-flex items-center gap-1.5 px-3 py-2 text-xs font-medium text-slate-700 bg-white border border-slate-200 rounded-lg hover:bg-slate-50 disabled:opacity-50 cursor-pointer whitespace-nowrap"
            >
              <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
              Clear results
            </button>
          )}
          <button
            type="button"
            onClick={() => void onRunCoreSuite()}
            disabled={runningBatch || runningId !== null}
            className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-medium text-white bg-teal-700 rounded-lg hover:bg-teal-800 disabled:opacity-50 cursor-pointer whitespace-nowrap"
          >
            <Play className="w-3.5 h-3.5" aria-hidden="true" />
            {runningBatch ? 'Running suite...' : 'Run core checks'}
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 xl:grid-cols-[1.15fr_0.85fr] gap-6 items-start">
        <section className="bg-white border border-slate-200 rounded-lg overflow-hidden">
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-slate-200 text-xs font-medium text-slate-500">
                  <th className="px-4 py-2.5 font-medium">Check</th>
                  <th className="px-4 py-2.5 font-medium">Result</th>
                  <th className="px-4 py-2.5 font-medium text-right">Time</th>
                  <th className="px-4 py-2.5 font-medium text-right">Action</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {filtered.map((script) => {
                  const res = results[script.id];
                  const isRunning = runningId === script.id;
                  const isSelected = selectedId === script.id;
                  return (
                    <tr
                      key={script.id}
                      onClick={() => setSelectedId(script.id)}
                      className={`cursor-pointer transition-colors ${
                        isSelected ? 'bg-teal-50/70' : 'hover:bg-slate-50'
                      }`}
                    >
                      <td className="px-4 py-3 min-w-[220px]">
                        <p className="text-sm font-medium text-slate-900">{script.label}</p>
                        <p className="font-mono text-xs text-slate-500 mt-0.5 truncate max-w-[360px]">
                          {script.command}
                        </p>
                      </td>
                      <td className="px-4 py-3 text-xs whitespace-nowrap">
                        {isRunning ? (
                          <span className="text-teal-700 font-medium">Running...</span>
                        ) : !res ? (
                          <span className="text-slate-400">Not run</span>
                        ) : res.ok ? (
                          <span className="inline-flex items-center gap-1 text-emerald-700 font-medium">
                            <CheckCircle2 className="w-3.5 h-3.5" aria-hidden="true" />
                            Pass (0)
                          </span>
                        ) : (
                          <span className="inline-flex items-center gap-1 text-red-700 font-medium">
                            <XCircle className="w-3.5 h-3.5" aria-hidden="true" />
                            Fail ({res.exitCode})
                          </span>
                        )}
                      </td>
                      <td className="px-4 py-3 text-xs font-mono tabular-nums text-slate-500 text-right whitespace-nowrap">
                        {res ? `${res.durationMs} ms` : '—'}
                      </td>
                      <td className="px-4 py-3 text-right whitespace-nowrap">
                        <button
                          type="button"
                          disabled={runningId !== null || runningBatch}
                          onClick={(e) => {
                            e.stopPropagation();
                            setSelectedId(script.id);
                            void onRunScript(script.id);
                          }}
                          className="px-3 py-1.5 text-xs font-medium text-slate-900 bg-white border border-slate-200 rounded-md hover:bg-slate-100 disabled:opacity-50 cursor-pointer"
                        >
                          Run
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </section>

        <section className="bg-white border border-slate-200 rounded-lg overflow-hidden xl:sticky xl:top-6 flex flex-col min-h-[420px]">
          <div className="px-5 py-3.5 border-b border-slate-200">
            <h2 className="text-sm font-semibold text-slate-900">
              {activeDef ? activeDef.label : 'Script output'}
            </h2>
            {activeDef && (
              <p className="font-mono text-xs text-slate-500 mt-0.5">{activeDef.command}</p>
            )}
          </div>
          <div className="flex-1 bg-slate-950 text-slate-100 p-4 font-mono text-xs leading-6 overflow-auto max-h-[560px]">
            {runningId === selectedId ? (
              <p className="text-teal-300">Executing offline script inside rorn/...</p>
            ) : !activeResult ? (
              <div className="space-y-2 text-slate-400">
                <p>{activeDef?.description ?? 'Select a verification script to inspect its output.'}</p>
                <p>Click Run to execute this script locally inside rorn/.</p>
              </div>
            ) : (
              <div className="space-y-3">
                <p className={activeResult.ok ? 'text-emerald-300 font-medium' : 'text-red-300 font-medium'}>
                  {activeResult.ok ? 'PASS' : 'FAIL'} · exit {activeResult.exitCode} · {activeResult.durationMs} ms
                  {activeResult.timedOut ? ' · timed out' : ''}
                </p>
                {activeResult.stdout && (
                  <pre className="whitespace-pre-wrap text-slate-100">{activeResult.stdout}</pre>
                )}
                {activeResult.stderr && (
                  <pre className="whitespace-pre-wrap text-red-300">{activeResult.stderr}</pre>
                )}
                {!activeResult.stdout && !activeResult.stderr && (
                  <p className="text-slate-400">No console output emitted.</p>
                )}
              </div>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
