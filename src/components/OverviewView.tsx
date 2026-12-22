import { AlertTriangle, ArrowUpRight, CheckCircle2, XCircle } from 'lucide-react';
import type { OverviewData, VerificationRunResult, ViewId } from '../types';

interface OverviewViewProps {
  overview: OverviewData;
  lastRun: VerificationRunResult | null;
  onNavigate: (view: ViewId) => void;
  onOpenFile: (relPath: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function OverviewView({ overview, lastRun, onNavigate, onOpenFile }: OverviewViewProps) {
  const abiMatchedCount = overview.abiSymbols.filter((s) => s.inHeader && s.inBridge).length;
  const legacyWorkflows = overview.workflows.filter((w) => /^phase\d+\.ya?ml$/.test(w));
  const legacyScripts = overview.phaseScripts.filter((s) => /^build_phase\d+\.sh$/.test(s));

  return (
    <div className="space-y-8">
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-6 pb-6 border-b border-slate-200">
        <div>
          <p className="text-xs font-medium text-slate-500">Workspace footprint</p>
          <p className="text-2xl font-semibold text-slate-900 tabular-nums mt-1">{overview.totalFiles} files</p>
          <p className="text-xs text-slate-500 tabular-nums mt-0.5">{formatBytes(overview.totalBytes)} in rorn/</p>
        </div>
        <div>
          <p className="text-xs font-medium text-slate-500">Rorn source files</p>
          <p className="text-2xl font-semibold text-slate-900 tabular-nums mt-1">{overview.rorFiles}</p>
          <p className="text-xs text-slate-500 mt-0.5">
            {overview.emptyFiles.length > 0
              ? `${overview.emptyFiles.length} empty on disk`
              : 'All populated'}
          </p>
        </div>
        <div>
          <p className="text-xs font-medium text-slate-500">C-ABI v{overview.abiVersion.replace(/u$/i, '')} parity</p>
          <p className="text-2xl font-semibold text-slate-900 tabular-nums mt-1">
            {abiMatchedCount} / {overview.abiSymbols.length}
          </p>
          <p className="text-xs text-slate-500 mt-0.5">Header and Rust bridge</p>
        </div>
        <div>
          <p className="text-xs font-medium text-slate-500">Target matrix</p>
          <p className="text-2xl font-semibold text-slate-900 tabular-nums mt-1">{overview.targets.length} targets</p>
          <p className="text-xs text-slate-500 mt-0.5">
            {lastRun
              ? `Last check: ${lastRun.ok ? 'Pass' : 'Fail'} (${lastRun.durationMs} ms)`
              : 'Android, desktop, Wasm'}
          </p>
        </div>
      </div>

      {overview.emptyFiles.length > 0 && (
        <section
          className="bg-amber-50 border border-amber-200 rounded-lg p-5"
          aria-label="Empty files detected"
        >
          <div className="flex items-start gap-3">
            <AlertTriangle className="w-5 h-5 text-amber-700 shrink-0 mt-0.5" aria-hidden="true" />
            <div className="min-w-0 flex-1">
              <h2 className="text-sm font-semibold text-amber-950">
                {overview.emptyFiles.length} empty files detected in rorn/
              </h2>
              <p className="text-xs text-amber-900 mt-1">
                Strict verification checks (Phase 4, Phase 6, and E2E smoke tests) fail when required source files contain 0 bytes.
              </p>
              <div className="flex flex-wrap gap-x-4 gap-y-1.5 mt-3">
                {overview.emptyFiles.map((filePath) => (
                  <button
                    key={filePath}
                    type="button"
                    onClick={() => onOpenFile(filePath)}
                    className="text-xs font-mono text-amber-900 underline decoration-amber-400 underline-offset-2 hover:text-amber-950 cursor-pointer"
                  >
                    {filePath}
                  </button>
                ))}
              </div>
            </div>
          </div>
        </section>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6 items-start">
        <section className="bg-white border border-slate-200 rounded-lg overflow-hidden">
          <div className="px-5 py-4 border-b border-slate-200 flex items-center justify-between gap-4">
            <h2 className="text-sm font-semibold text-slate-900">Host toolchain</h2>
            <span className="text-xs text-slate-500">Local runtime detection</span>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="border-b border-slate-200 text-xs font-medium text-slate-500">
                  <th className="px-5 py-2.5 font-medium">Tool</th>
                  <th className="px-5 py-2.5 font-medium">State</th>
                  <th className="px-5 py-2.5 font-medium">Version</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {overview.toolchain.map((tool) => (
                  <tr key={tool.name} className="hover:bg-slate-50">
                    <td className="px-5 py-2.5 font-mono text-xs text-slate-900">{tool.name}</td>
                    <td className="px-5 py-2.5 text-xs whitespace-nowrap">
                      {tool.available ? (
                        <span className="inline-flex items-center gap-1.5 text-emerald-700 font-medium">
                          <CheckCircle2 className="w-3.5 h-3.5" aria-hidden="true" />
                          Available
                        </span>
                      ) : (
                        <span className="inline-flex items-center gap-1.5 text-slate-500">
                          <XCircle className="w-3.5 h-3.5" aria-hidden="true" />
                          Missing
                        </span>
                      )}
                    </td>
                    <td className="px-5 py-2.5 font-mono text-xs text-slate-600 truncate max-w-[260px]">
                      {tool.version}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        <section className="bg-white border border-slate-200 rounded-lg overflow-hidden">
          <div className="px-5 py-4 border-b border-slate-200 flex items-center justify-between gap-4">
            <h2 className="text-sm font-semibold text-slate-900">Consolidation and ABI health</h2>
            <button
              type="button"
              onClick={() => onNavigate('verification')}
              className="text-xs font-medium text-teal-700 hover:text-teal-900 inline-flex items-center gap-1 whitespace-nowrap shrink-0 cursor-pointer"
            >
              Open checks
              <ArrowUpRight className="w-3.5 h-3.5" aria-hidden="true" />
            </button>
          </div>
          <div className="divide-y divide-slate-100 text-sm">
            <div className="px-5 py-3 flex items-center justify-between gap-4">
              <div>
                <p className="font-medium text-slate-900">GitHub Actions workflows</p>
                <p className="text-xs text-slate-500 font-mono mt-0.5">{overview.workflows.join(', ') || 'None'}</p>
              </div>
              <span className={`text-xs font-medium whitespace-nowrap ${legacyWorkflows.length === 0 ? 'text-emerald-700' : 'text-amber-700'}`}>
                {legacyWorkflows.length === 0 ? 'Consolidated' : `${legacyWorkflows.length} legacy`}
              </span>
            </div>
            <div className="px-5 py-3 flex items-center justify-between gap-4">
              <div>
                <p className="font-medium text-slate-900">Phase build runners</p>
                <p className="text-xs text-slate-500 font-mono mt-0.5">{overview.phaseScripts.join(', ') || 'None'}</p>
              </div>
              <span className={`text-xs font-medium whitespace-nowrap ${legacyScripts.length === 0 ? 'text-emerald-700' : 'text-amber-700'}`}>
                {legacyScripts.length === 0 ? 'Consolidated' : `${legacyScripts.length} legacy`}
              </span>
            </div>
            <div className="px-5 py-3 flex items-center justify-between gap-4">
              <div>
                <p className="font-medium text-slate-900">Phase 0 freeze checker</p>
                <p className="text-xs text-slate-500 font-mono mt-0.5">scripts/freeze_check.sh</p>
              </div>
              <span className={`text-xs font-medium whitespace-nowrap ${overview.hasFreezeCheck ? 'text-emerald-700' : 'text-red-700'}`}>
                {overview.hasFreezeCheck ? 'Present' : 'Missing'}
              </span>
            </div>
            <div className="px-5 py-3 flex items-center justify-between gap-4">
              <div>
                <p className="font-medium text-slate-900">Exported C-ABI symbols</p>
                <p className="text-xs text-slate-500 font-mono mt-0.5">
                  {overview.abiSymbols.map((s) => s.name).join(' · ')}
                </p>
              </div>
              <span className={`text-xs font-medium whitespace-nowrap ${abiMatchedCount === overview.abiSymbols.length ? 'text-emerald-700' : 'text-red-700'}`}>
                {abiMatchedCount === overview.abiSymbols.length ? 'In sync' : 'Mismatch'}
              </span>
            </div>
          </div>
        </section>
      </div>

      <section className="bg-white border border-slate-200 rounded-lg overflow-hidden">
        <div className="px-5 py-4 border-b border-slate-200 flex items-center justify-between gap-4">
          <h2 className="text-sm font-semibold text-slate-900">Release target matrix</h2>
          <button
            type="button"
            onClick={() => onOpenFile('release/matrix/targets_matrix.json')}
            className="text-xs font-mono text-slate-600 hover:text-slate-900 cursor-pointer whitespace-nowrap shrink-0"
          >
            release/matrix/targets_matrix.json
          </button>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-left text-sm">
            <thead>
              <tr className="border-b border-slate-200 text-xs font-medium text-slate-500">
                <th className="px-5 py-2.5 font-medium">Target ID</th>
                <th className="px-5 py-2.5 font-medium">Platform</th>
                <th className="px-5 py-2.5 font-medium">Rust triple</th>
                <th className="px-5 py-2.5 font-medium">Artifact</th>
                <th className="px-5 py-2.5 font-medium">SIMD tier</th>
                <th className="px-5 py-2.5 font-medium text-right">Page alignment</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {overview.targets.map((target) => (
                <tr key={target.id} className="hover:bg-slate-50">
                  <td className="px-5 py-2.5 font-mono text-xs text-slate-900 whitespace-nowrap">{target.id}</td>
                  <td className="px-5 py-2.5 text-xs text-slate-600 capitalize">{target.platform}</td>
                  <td className="px-5 py-2.5 font-mono text-xs text-slate-600 whitespace-nowrap">{target.rust_triple}</td>
                  <td className="px-5 py-2.5 font-mono text-xs text-slate-900 whitespace-nowrap">{target.artifact_name}</td>
                  <td className="px-5 py-2.5 text-xs text-slate-700 font-mono">{target.simd_tier}</td>
                  <td className="px-5 py-2.5 text-xs text-slate-700 font-mono tabular-nums text-right whitespace-nowrap">
                    {target.page_alignment_bytes.toLocaleString()} B
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}
