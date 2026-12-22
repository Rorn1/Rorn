export type ViewId = 'overview' | 'compiler' | 'files' | 'verification';

export type FileCategory = 'spec' | 'schema' | 'source' | 'code' | 'script' | 'config' | 'doc';

export interface RornSample {
  id: string;
  label: string;
  summary: string;
  type: 'repo' | 'inline';
  path?: string;
  code: string;
}

export interface WorkspaceFileEntry {
  path: string;
  name: string;
  category: FileCategory;
  bytes: number;
  lines: number;
  isEmpty: boolean;
  modifiedAt: string;
}

export interface ToolchainStatus {
  name: string;
  available: boolean;
  version: string;
}

export interface TargetEntry {
  id: string;
  platform: string;
  abi?: string;
  os?: string;
  arch?: string;
  rust_triple: string;
  artifact_name: string;
  extensions: string[];
  page_alignment_bytes: number;
  strip_symbols: boolean;
  simd_tier: string;
}

export interface VerificationScriptDef {
  id: string;
  label: string;
  command: string;
  category: 'Core' | 'Phase' | 'Quality';
  description: string;
}

export interface VerificationRunResult {
  id: string;
  label: string;
  command: string;
  exitCode: number;
  ok: boolean;
  durationMs: number;
  stdout: string;
  stderr: string;
  ranAt: string;
  timedOut: boolean;
}

export interface OverviewData {
  rootExists: boolean;
  totalFiles: number;
  totalBytes: number;
  rorFiles: number;
  emptyFiles: string[];
  workflows: string[];
  phaseScripts: string[];
  hasFreezeCheck: boolean;
  toolchain: ToolchainStatus[];
  targets: TargetEntry[];
  verificationScripts: VerificationScriptDef[];
  smokeEntries: Array<{ path: string; contract: string; bytes: number; exists: boolean; isEmpty: boolean }>;
  abiSymbols: Array<{ name: string; inHeader: boolean; inBridge: boolean }>;
  abiVersion: string;
}

export interface FileContentResponse {
  path: string;
  category: FileCategory;
  bytes: number;
  lines: number;
  isEmpty: boolean;
  modifiedAt: string;
  content: string;
}

export interface CCheckResponse {
  available: boolean;
  ok: boolean;
  exitCode: number;
  output: string;
  compiler: string;
}
