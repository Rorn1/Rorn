import { useCallback, useEffect, useState } from 'react';
import { CompilerView } from './components/CompilerView';
import { FilesView } from './components/FilesView';
import { OverviewView } from './components/OverviewView';
import { Sidebar } from './components/Sidebar';
import { VerificationView } from './components/VerificationView';
import type {
  FileContentResponse,
  OverviewData,
  RornSample,
  VerificationRunResult,
  ViewId,
  WorkspaceFileEntry,
} from './types';

const RORN_SAMPLES: RornSample[] = [
  {
    id: 'hello',
    label: 'examples/hello.ror',
    summary: 'Minimal Hello Rorn program (58 B source -> 42 B .rir / 38 B stripped).',
    type: 'repo',
    path: 'examples/hello.ror',
    code: 'f main() {\n  v msg = "Hello Rorn";\n  print(msg);\n  r 0;\n}\n',
  },
  {
    id: 'stage1',
    label: 'selfhost/stage1_check.ror',
    summary: 'Stage-1 self-hosting smoke check with typed helper function and return.',
    type: 'repo',
    path: 'selfhost/stage1_check.ror',
    code: 'f stage_id(): i {\n  r 1;\n}\n\nf main(): i {\n  v banner: s = "rorn-stage1-check:ok";\n  v stage: i = stage_id();\n  print(banner);\n  r stage - 1;\n}\n',
  },
  {
    id: 'arithmetic',
    label: 'Arithmetic & precedence',
    summary: 'Typed variables, operator precedence (*, / before +, -), and return.',
    type: 'inline',
    code: 'f add_scaled(a: i, b: i, scale: i): i {\n  v sum: i = a + b;\n  r sum * scale;\n}\n\nf main(): i {\n  v result: i = 2 + 3 * 4 - 8 / 2;\n  print(result);\n  r result;\n}\n',
  },
  {
    id: 'dedup',
    label: 'Symbol deduplication',
    summary: 'Repeats identical strings and print() calls so each interns only once in .rir.',
    type: 'inline',
    code: 'f log_status(tag: s): i {\n  v prefix: s = "rorn-ok";\n  print(prefix);\n  print(tag);\n  print(prefix);\n  r 0;\n}\n\nf main(): i {\n  v label: s = "rorn-ok";\n  print(label);\n  r log_status(label);\n}\n',
  },
  {
    id: 'zigzag',
    label: 'Negative ints (ZigZag)',
    summary: 'Encodes small negative i64 literals into 1-byte ZigZag + LEB128 varints.',
    type: 'inline',
    code: 'f delta(base: i): i {\n  v low: i = -1;\n  v high: i = -64;\n  v span: i = base + high - low;\n  r span;\n}\n\nf main(): i {\n  v out: i = delta(100);\n  print(out);\n  r 0;\n}\n',
  },
  {
    id: 'tensor_demo',
    label: 'Tensor helper (q8_0)',
    summary: 'Uses compact Rorn tensor type (t) and shard-block byte math (36 B / 32 weights).',
    type: 'inline',
    code: 'f q8_block_bytes(blocks: i): i {\n  v bytes_per_block: i = 36;\n  r blocks * bytes_per_block;\n}\n\nf main(): i {\n  v note: s = "q8_0-bytes";\n  v total: i = q8_block_bytes(8);\n  print(note);\n  print(total);\n  r 0;\n}\n',
  },
];

const DEFAULT_SOURCE = RORN_SAMPLES[0].code;

const VIEW_TITLES: Record<ViewId, string> = {
  overview: 'Overview',
  compiler: 'Compiler',
  files: 'Code & Files',
  verification: 'Verification',
};

const CORE_SUITE_IDS = [
  'freeze_check',
  'verify_abi',
  'verify_kernels',
  'verify_growth',
  'bootstrap_verify',
  'collect_offline_diag',
  'phase_13',
  'run_e2e',
];

export default function App() {
  const [activeView, setActiveView] = useState<ViewId>('overview');
  const [overview, setOverview] = useState<OverviewData | null>(null);
  const [files, setFiles] = useState<WorkspaceFileEntry[]>([]);
  const [selectedFile, setSelectedFile] = useState<FileContentResponse | null>(null);
  const [loadingFile, setLoadingFile] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [editorSource, setEditorSource] = useState(DEFAULT_SOURCE);
  const [editorLabel, setEditorLabel] = useState('examples/hello.ror');

  const [results, setResults] = useState<Record<string, VerificationRunResult>>({});
  const [lastRun, setLastRun] = useState<VerificationRunResult | null>(null);
  const [runningId, setRunningId] = useState<string | null>(null);
  const [runningBatch, setRunningBatch] = useState(false);

  const loadWorkspace = useCallback(async () => {
    setLoadError(null);
    try {
      const [ovRes, filesRes] = await Promise.all([
        fetch('/api/overview'),
        fetch('/api/files'),
      ]);
      if (!ovRes.ok || !filesRes.ok) {
        throw new Error('Failed to load workspace metadata from server.');
      }
      const ovData = (await ovRes.json()) as OverviewData;
      const filesData = (await filesRes.json()) as { files: WorkspaceFileEntry[] };
      setOverview(ovData);
      setFiles(filesData.files);
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : 'Unable to reach local server.');
    }
  }, []);

  useEffect(() => {
    void loadWorkspace();
  }, [loadWorkspace]);

  const fetchFile = useCallback(async (relPath: string): Promise<FileContentResponse> => {
    const res = await fetch(`/api/file?path=${encodeURIComponent(relPath)}`);
    if (!res.ok) {
      throw new Error(`Could not read rorn/${relPath}`);
    }
    return (await res.json()) as FileContentResponse;
  }, []);

  const handleSelectFile = useCallback(
    async (relPath: string) => {
      setLoadingFile(true);
      setActiveView('files');
      try {
        const data = await fetchFile(relPath);
        setSelectedFile(data);
      } catch {
        setSelectedFile(null);
      } finally {
        setLoadingFile(false);
      }
    },
    [fetchFile],
  );

  const handleSelectView = useCallback(
    (view: ViewId) => {
      setActiveView(view);
      if (view === 'files' && !selectedFile) {
        const defaultPath = files.some((f) => f.path === 'examples/hello.ror')
          ? 'examples/hello.ror'
          : files.some((f) => f.path === 'spec/grammar.ebnf')
            ? 'spec/grammar.ebnf'
            : files[0]?.path;
        if (defaultPath) {
          void handleSelectFile(defaultPath);
        }
      }
    },
    [files, handleSelectFile, selectedFile],
  );

  const handleLoadRepoIntoCompiler = useCallback(
    async (relPath: string) => {
      const data = await fetchFile(relPath);
      if (data.isEmpty) {
        throw new Error('File is empty');
      }
      setEditorSource(data.content);
      setEditorLabel(data.path);
    },
    [fetchFile],
  );

  const handleRunScript = useCallback(async (id: string) => {
    setRunningId(id);
    try {
      const res = await fetch('/api/verify', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ id }),
      });
      const data = (await res.json()) as VerificationRunResult;
      setResults((prev) => ({ ...prev, [id]: data }));
      setLastRun(data);
    } finally {
      setRunningId(null);
    }
  }, []);

  const handleRunCoreSuite = useCallback(async () => {
    setRunningBatch(true);
    try {
      for (const id of CORE_SUITE_IDS) {
        setRunningId(id);
        const res = await fetch('/api/verify', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ id }),
        });
        const data = (await res.json()) as VerificationRunResult;
        setResults((prev) => ({ ...prev, [id]: data }));
        setLastRun(data);
      }
    } finally {
      setRunningId(null);
      setRunningBatch(false);
    }
  }, []);

  const headerAction = (
    <button
      type="button"
      onClick={() => handleSelectView(activeView === 'compiler' ? 'verification' : 'compiler')}
      className="px-4 py-2 text-xs font-medium text-white bg-slate-900 rounded-lg hover:bg-slate-800 whitespace-nowrap shrink-0 cursor-pointer"
    >
      {activeView === 'compiler' ? 'Run verification' : 'Open compiler'}
    </button>
  );

  return (
    <div className="min-h-screen flex flex-col md:flex-row bg-slate-50 text-slate-900">
      <Sidebar
        activeView={activeView}
        onSelectView={handleSelectView}
        totalFiles={overview?.totalFiles ?? 0}
        emptyFileCount={overview?.emptyFiles.length ?? 0}
        workflowCount={overview?.workflows.length ?? 0}
        phaseScriptCount={overview?.phaseScripts.length ?? 0}
      />

      <div className="flex-1 min-w-0 flex flex-col">
        <header className="h-16 px-6 lg:px-8 bg-white border-b border-slate-200 flex items-center justify-between gap-8 shrink-0">
          <div className="flex items-center gap-2 text-sm min-w-0 whitespace-nowrap">
            <span className="text-slate-500">Rorn Workspace</span>
            <span className="text-slate-300" aria-hidden="true">/</span>
            <h1 className="font-semibold text-slate-900 truncate">{VIEW_TITLES[activeView]}</h1>
          </div>
          {headerAction}
        </header>

        <main className="flex-1 p-6 lg:p-8 max-w-[1360px] w-full">
          {loadError ? (
            <div className="bg-red-50 border border-red-200 rounded-lg p-6 text-sm text-red-900 flex items-center justify-between gap-4">
              <span>{loadError}</span>
              <button
                type="button"
                onClick={() => void loadWorkspace()}
                className="px-3.5 py-2 text-xs font-medium text-white bg-red-700 rounded-lg hover:bg-red-800 whitespace-nowrap cursor-pointer"
              >
                Retry
              </button>
            </div>
          ) : !overview ? (
            <div className="space-y-4">
              <div className="h-20 bg-slate-200/70 rounded-lg animate-pulse" />
              <div className="h-64 bg-slate-200/70 rounded-lg animate-pulse" />
            </div>
          ) : activeView === 'overview' ? (
            <OverviewView
              overview={overview}
              lastRun={lastRun}
              onNavigate={setActiveView}
              onOpenFile={(p) => void handleSelectFile(p)}
            />
          ) : activeView === 'compiler' ? (
            <CompilerView
              source={editorSource}
              sourceLabel={editorLabel}
              samples={RORN_SAMPLES}
              onChangeSource={(next, label) => {
                setEditorSource(next);
                if (label) setEditorLabel(label);
              }}
              onLoadRepoFile={handleLoadRepoIntoCompiler}
            />
          ) : activeView === 'files' ? (
            <FilesView
              files={files}
              selectedFile={selectedFile}
              loadingFile={loadingFile}
              onSelectFile={(p) => void handleSelectFile(p)}
              onOpenInCompiler={(content, relPath) => {
                setEditorSource(content);
                setEditorLabel(relPath);
                setActiveView('compiler');
              }}
            />
          ) : (
            <VerificationView
              scripts={overview.verificationScripts}
              results={results}
              runningId={runningId}
              runningBatch={runningBatch}
              onRunScript={handleRunScript}
              onRunCoreSuite={handleRunCoreSuite}
              onClearHistory={() => {
                setResults({});
                setLastRun(null);
              }}
            />
          )}
        </main>
      </div>
    </div>
  );
}
