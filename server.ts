import { execFile } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { promisify } from 'node:util';
import express from 'express';
import type { Request, Response } from 'express';
import type {
  FileCategory,
  OverviewData,
  TargetEntry,
  ToolchainStatus,
  VerificationRunResult,
  VerificationScriptDef,
  WorkspaceFileEntry,
} from './src/types.ts';

const execFileAsync = promisify(execFile);
const APP_ROOT = process.cwd();
const RORN_ROOT = path.resolve(APP_ROOT, 'rorn');
const PORT = Number(process.env.PORT || 3000);

interface AllowedScript extends VerificationScriptDef {
  bin: string;
  args: string[];
}

const VERIFICATION_SCRIPTS: AllowedScript[] = [
  {
    id: 'freeze_check',
    label: 'Phase 0 Freeze Check',
    command: 'sh scripts/freeze_check.sh',
    category: 'Core',
    description: 'Verifies frozen spec files, JSON schemas, and core contract invariants.',
    bin: 'sh',
    args: ['scripts/freeze_check.sh'],
  },
  {
    id: 'phase_list',
    label: 'List Build Phases',
    command: 'bash scripts/build_phase.sh --list',
    category: 'Core',
    description: 'Prints the supported phases registered inside the unified build runner.',
    bin: 'bash',
    args: ['scripts/build_phase.sh', '--list'],
  },
  {
    id: 'phase_all_check',
    label: 'All Phases (Static Check)',
    command: 'bash scripts/build_phase.sh --all --check-only',
    category: 'Core',
    description: 'Checks structure, syntax, JSON schemas, and consolidation across Phases 1–13.',
    bin: 'bash',
    args: ['scripts/build_phase.sh', '--all', '--check-only'],
  },
  {
    id: 'phase_all',
    label: 'All Phases (Full Run)',
    command: 'bash scripts/build_phase.sh --all',
    category: 'Core',
    description: 'Runs Phases 1–13 plus ABI, kernel, bootstrap, E2E, GA, LTS, diag, and Cargo hooks.',
    bin: 'bash',
    args: ['scripts/build_phase.sh', '--all'],
  },
  {
    id: 'verify_abi',
    label: 'C-ABI Symbol Audit',
    command: 'bash tests/verify_abi.sh',
    category: 'Quality',
    description: 'Matches rorn_abi.h declarations against bridge/c_abi/src/lib.rs and runs C99 check.',
    bin: 'bash',
    args: ['tests/verify_abi.sh'],
  },
  {
    id: 'verify_kernels',
    label: 'AI Kernels Baseline',
    command: 'bash ai/kernels_native/verify_kernels.sh',
    category: 'Quality',
    description: 'Checks quant_stub.rs baseline exports and runs rorn_ai tests if Cargo is available.',
    bin: 'bash',
    args: ['ai/kernels_native/verify_kernels.sh'],
  },
  {
    id: 'verify_growth',
    label: 'Shard Growth Invariants',
    command: 'bash ai/loop/verify_growth.sh',
    category: 'Quality',
    description: 'Validates RSHD, CRC-32, quantization tags, and atomic fsync markers in shard_protocol.md.',
    bin: 'bash',
    args: ['ai/loop/verify_growth.sh'],
  },
  {
    id: 'bootstrap_verify',
    label: 'Stage-1 Bootstrap Check',
    command: 'bash selfhost/bootstrap_verify.sh',
    category: 'Quality',
    description: 'Checks stage1_check.ror and verifies deterministic .rir bytes when rorc is built.',
    bin: 'bash',
    args: ['selfhost/bootstrap_verify.sh'],
  },
  {
    id: 'run_e2e',
    label: 'E2E Smoke Matrix',
    command: 'bash tests/e2e/run_e2e.sh',
    category: 'Quality',
    description: 'Audits every .ror entry in tests/e2e/smoke_matrix.txt and C-ABI v1 declarations.',
    bin: 'bash',
    args: ['tests/e2e/run_e2e.sh'],
  },
  {
    id: 'verify_ga',
    label: 'GA v1.0.0 Artifact Audit',
    command: 'bash release/ga/verify_ga.sh',
    category: 'Quality',
    description: 'Validates GA manifest, local registry index, and single CI/build runner hygiene.',
    bin: 'bash',
    args: ['release/ga/verify_ga.sh'],
  },
  {
    id: 'check_lts_compat',
    label: 'LTS ABI Compatibility Guard',
    command: 'bash tests/compat/check_lts_compat.sh',
    category: 'Quality',
    description: 'Checks all 12 frozen C-ABI v1 symbols/constants and GA manifest invariants.',
    bin: 'bash',
    args: ['tests/compat/check_lts_compat.sh'],
  },
  {
    id: 'collect_offline_diag',
    label: 'Offline Diagnostics Bundle',
    command: 'bash tooling/diag/collect_offline_diag.sh --dry-run',
    category: 'Quality',
    description: 'Prints telemetry-free diagnostic metadata snapshot (no network, no .env, no PII).',
    bin: 'bash',
    args: ['tooling/diag/collect_offline_diag.sh', '--dry-run'],
  },
  {
    id: 'run_benchmarks',
    label: 'Host Baseline Probe',
    command: 'bash bench/scripts/run_benchmarks.sh',
    category: 'Quality',
    description: 'Reports OS, CPU, RAM, and hello.ror byte footprint without fabricating metrics.',
    bin: 'bash',
    args: ['bench/scripts/run_benchmarks.sh'],
  },
  ...Array.from({ length: 13 }, (_, i) => {
    const phase = i + 1;
    return {
      id: `phase_${phase}`,
      label: `Phase ${phase} Check`,
      command: `bash scripts/build_phase.sh --phase ${phase}`,
      category: 'Phase' as const,
      description: `Executes verification checks for Phase ${phase} via build_phase.sh.`,
      bin: 'bash',
      args: ['scripts/build_phase.sh', '--phase', String(phase)],
    };
  }),
];

const SCRIPT_MAP = new Map<string, AllowedScript>(VERIFICATION_SCRIPTS.map((s) => [s.id, s]));

function classifyFile(relPath: string): FileCategory {
  if (relPath.endsWith('.ror')) return 'source';
  if (relPath.endsWith('.sh')) return 'script';
  if (relPath.startsWith('schemas/') || relPath.endsWith('.schema.json')) return 'schema';
  if (relPath.startsWith('spec/') || relPath.startsWith('ai/spec/') || relPath.endsWith('.ebnf') || relPath.endsWith('.wit') || relPath.endsWith('.h')) {
    return 'spec';
  }
  if (/\.(rs|c|cpp|py|js|ts|tsx|kt|swift)$/.test(relPath)) return 'code';
  if (relPath.endsWith('.json') || relPath.endsWith('.toml') || relPath.endsWith('.yml') || relPath.endsWith('.yaml') || relPath.endsWith('.txt')) {
    return 'config';
  }
  return 'doc';
}

function walkRornFiles(dir: string, acc: WorkspaceFileEntry[] = []): WorkspaceFileEntry[] {
  if (!fs.existsSync(dir)) return acc;
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  for (const entry of entries) {
    if (entry.name === 'target' || entry.name === 'dist' || entry.name === '.git' || entry.name === '__pycache__') {
      continue;
    }
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walkRornFiles(full, acc);
    } else if (entry.isFile()) {
      const stat = fs.statSync(full);
      const rel = path.relative(RORN_ROOT, full).replace(/\\/g, '/');
      let lines = 0;
      if (stat.size > 0 && stat.size < 256 * 1024) {
        const text = fs.readFileSync(full, 'utf8');
        lines = text.split('\n').length;
      }
      acc.push({
        path: rel,
        name: entry.name,
        category: classifyFile(rel),
        bytes: stat.size,
        lines,
        isEmpty: stat.size === 0,
        modifiedAt: stat.mtime.toISOString(),
      });
    }
  }
  return acc.sort((a, b) => a.path.localeCompare(b.path));
}

function resolveSafeRornPath(relInput: string): string | null {
  if (!relInput || relInput.includes('\0') || path.isAbsolute(relInput)) return null;
  const normalized = path.posix.normalize(relInput.replace(/\\/g, '/'));
  if (normalized.startsWith('..') || normalized.includes('/../')) return null;
  const resolved = path.resolve(RORN_ROOT, normalized);
  if (resolved !== RORN_ROOT && !resolved.startsWith(RORN_ROOT + path.sep)) return null;
  return resolved;
}

async function probeTool(name: string, args: string[]): Promise<ToolchainStatus> {
  try {
    const { stdout, stderr } = await execFileAsync(name, args, { timeout: 3000 });
    const raw = (stdout || stderr || '').trim().split('\n')[0] || 'Installed';
    return { name, available: true, version: raw.slice(0, 72) };
  } catch {
    return { name, available: false, version: 'Not installed' };
  }
}

function parseSmokeMatrix(): OverviewData['smokeEntries'] {
  const matrixPath = path.join(RORN_ROOT, 'tests/e2e/smoke_matrix.txt');
  if (!fs.existsSync(matrixPath)) return [];
  const raw = fs.readFileSync(matrixPath, 'utf8');
  const results: OverviewData['smokeEntries'] = [];
  for (const rawLine of raw.split('\n')) {
    const line = rawLine.trim();
    if (!line || line.startsWith('#')) continue;
    const [p, c] = line.split('|').map((s) => s.trim());
    if (!p) continue;
    const full = resolveSafeRornPath(p);
    const exists = Boolean(full && fs.existsSync(full));
    const bytes = exists && full ? fs.statSync(full).size : 0;
    results.push({ path: p, contract: c || '', bytes, exists, isEmpty: exists && bytes === 0 });
  }
  return results;
}

function inspectAbiSymbols(): { version: string; symbols: OverviewData['abiSymbols'] } {
  const headerPath = path.join(RORN_ROOT, 'bridge/c_abi/rorn_abi.h');
  const bridgePath = path.join(RORN_ROOT, 'bridge/c_abi/src/lib.rs');
  const headerText = fs.existsSync(headerPath) ? fs.readFileSync(headerPath, 'utf8') : '';
  const bridgeText = fs.existsSync(bridgePath) ? fs.readFileSync(bridgePath, 'utf8') : '';
  const verMatch = headerText.match(/#define\s+RORN_ABI_VERSION\s+(\d+u?)/);
  const names = ['rorn_abi_version', 'rorn_check_src', 'rorn_compile_to_rir', 'rorn_emit_c', 'rorn_free_buf'];
  return {
    version: verMatch ? verMatch[1] : 'unknown',
    symbols: names.map((name) => ({
      name,
      inHeader: new RegExp(`\\b${name}\\s*\\(`).test(headerText),
      inBridge: new RegExp(`pub\\s+extern\\s+"C"\\s+fn\\s+${name}\\s*\\(`).test(bridgeText),
    })),
  };
}

function readTargets(): TargetEntry[] {
  const matrixPath = path.join(RORN_ROOT, 'release/matrix/targets_matrix.json');
  if (!fs.existsSync(matrixPath)) return [];
  try {
    const data = JSON.parse(fs.readFileSync(matrixPath, 'utf8')) as { targets?: TargetEntry[] };
    return Array.isArray(data.targets) ? data.targets : [];
  } catch {
    return [];
  }
}

async function createServer() {
  const app = express();
  app.use(express.json({ limit: '512kb' }));

  app.get('/api/overview', async (_req: Request, res: Response) => {
    const rootExists = fs.existsSync(RORN_ROOT);
    const files = rootExists ? walkRornFiles(RORN_ROOT) : [];
    const totalBytes = files.reduce((sum, f) => sum + f.bytes, 0);
    const rorFiles = files.filter((f) => f.path.endsWith('.ror')).length;
    const emptyFiles = files.filter((f) => f.isEmpty).map((f) => f.path);

    const wfDir = path.join(RORN_ROOT, '.github/workflows');
    const workflows = fs.existsSync(wfDir)
      ? fs.readdirSync(wfDir).filter((n) => n.endsWith('.yml') || n.endsWith('.yaml')).sort()
      : [];

    const scDir = path.join(RORN_ROOT, 'scripts');
    const phaseScripts = fs.existsSync(scDir)
      ? fs.readdirSync(scDir).filter((n) => n.startsWith('build_phase') && n.endsWith('.sh')).sort()
      : [];

    const hasFreezeCheck = fs.existsSync(path.join(RORN_ROOT, 'scripts/freeze_check.sh'));

    const toolchain = await Promise.all([
      probeTool('gcc', ['--version']),
      probeTool('python3', ['--version']),
      probeTool('node', ['--version']),
      probeTool('cargo', ['--version']),
      probeTool('rustc', ['--version']),
    ]);

    const abi = inspectAbiSymbols();

    const payload: OverviewData = {
      rootExists,
      totalFiles: files.length,
      totalBytes,
      rorFiles,
      emptyFiles,
      workflows,
      phaseScripts,
      hasFreezeCheck,
      toolchain,
      targets: readTargets(),
      verificationScripts: VERIFICATION_SCRIPTS.map(({ id, label, command, category, description }) => ({
        id,
        label,
        command,
        category,
        description,
      })),
      smokeEntries: parseSmokeMatrix(),
      abiSymbols: abi.symbols,
      abiVersion: abi.version,
    };
    res.json(payload);
  });

  app.get('/api/files', (_req: Request, res: Response) => {
    const files = walkRornFiles(RORN_ROOT);
    res.json({ files });
  });

  app.get('/api/file', (req: Request, res: Response) => {
    const relPath = typeof req.query.path === 'string' ? req.query.path : '';
    const fullPath = resolveSafeRornPath(relPath);
    if (!fullPath || !fs.existsSync(fullPath) || !fs.statSync(fullPath).isFile()) {
      res.status(404).json({ error: 'File not found inside rorn/.' });
      return;
    }
    const stat = fs.statSync(fullPath);
    if (stat.size > 512 * 1024) {
      res.status(413).json({ error: 'File exceeds 512 KB preview limit.' });
      return;
    }
    const content = fs.readFileSync(fullPath, 'utf8');
    const normalizedRel = path.relative(RORN_ROOT, fullPath).replace(/\\/g, '/');
    res.json({
      path: normalizedRel,
      category: classifyFile(normalizedRel),
      bytes: stat.size,
      lines: stat.size === 0 ? 0 : content.split('\n').length,
      isEmpty: stat.size === 0,
      modifiedAt: stat.mtime.toISOString(),
      content,
    });
  });

  app.post('/api/verify', async (req: Request, res: Response) => {
    const id = typeof req.body?.id === 'string' ? req.body.id : '';
    const def = SCRIPT_MAP.get(id);
    if (!def) {
      res.status(400).json({ error: 'Unknown verification script id.' });
      return;
    }
    const started = Date.now();
    try {
      const { stdout, stderr } = await execFileAsync(def.bin, def.args, {
        cwd: RORN_ROOT,
        timeout: 15000,
        maxBuffer: 1024 * 1024,
      });
      const result: VerificationRunResult = {
        id: def.id,
        label: def.label,
        command: def.command,
        exitCode: 0,
        ok: true,
        durationMs: Date.now() - started,
        stdout: stdout || '',
        stderr: stderr || '',
        ranAt: new Date().toISOString(),
        timedOut: false,
      };
      res.json(result);
    } catch (err) {
      const e = err as { code?: number | string; killed?: boolean; stdout?: string; stderr?: string; message?: string };
      const exitCode = typeof e.code === 'number' ? e.code : 1;
      const result: VerificationRunResult = {
        id: def.id,
        label: def.label,
        command: def.command,
        exitCode,
        ok: false,
        durationMs: Date.now() - started,
        stdout: e.stdout || '',
        stderr: e.stderr || e.message || '',
        ranAt: new Date().toISOString(),
        timedOut: Boolean(e.killed),
      };
      res.json(result);
    }
  });

  app.post('/api/check-c', (req: Request, res: Response) => {
    const code = typeof req.body?.code === 'string' ? req.body.code : '';
    if (!code.trim()) {
      res.status(400).json({ error: 'Empty C source provided.' });
      return;
    }
    const child = execFile(
      'gcc',
      ['-std=c11', '-Wall', '-Wextra', '-fsyntax-only', '-x', 'c', '-'],
      { timeout: 5000, maxBuffer: 256 * 1024 },
      (err, stdout, stderr) => {
        if (err && (err as NodeJS.ErrnoException).code === 'ENOENT') {
          res.json({
            available: false,
            ok: false,
            exitCode: 127,
            output: 'gcc is not installed on this host.',
            compiler: 'unavailable',
          });
          return;
        }
        const exitCode = err && typeof (err as { code?: number }).code === 'number' ? (err as { code: number }).code : err ? 1 : 0;
        const output = `${stdout || ''}${stderr || ''}`.trim() || (exitCode === 0 ? 'Syntax valid (0 warnings, 0 errors).' : 'Syntax check failed.');
        res.json({
          available: true,
          ok: exitCode === 0,
          exitCode,
          output,
          compiler: 'gcc -std=c11 -Wall -Wextra -fsyntax-only',
        });
      },
    );
    child.stdin?.write(code);
    child.stdin?.end();
  });

  if (process.env.NODE_ENV === 'production') {
    const distDir = path.resolve(APP_ROOT, 'dist');
    app.use(express.static(distDir));
    app.get(/^(?!\/api).*/, (_req: Request, res: Response) => {
      res.sendFile(path.join(distDir, 'index.html'));
    });
  } else {
    const { createServer: createViteServer } = await import('vite');
    const vite = await createViteServer({
      server: { middlewareMode: true, hmr: process.env.DISABLE_HMR !== 'true' },
      appType: 'spa',
    });
    app.use(vite.middlewares);
  }

  app.listen(PORT, '0.0.0.0', () => {
    console.log(`Rorn Workbench listening on http://localhost:${PORT}`);
  });
}

createServer().catch((err) => {
  console.error('Failed to start server:', err);
  process.exit(1);
});
