export type TokenKind =
  | { type: 'Fn' }
  | { type: 'Var' }
  | { type: 'Return' }
  | { type: 'Ident'; value: string }
  | { type: 'Int'; value: bigint }
  | { type: 'Str'; value: string }
  | { type: 'LParen' }
  | { type: 'RParen' }
  | { type: 'LBrace' }
  | { type: 'RBrace' }
  | { type: 'Colon' }
  | { type: 'Semicolon' }
  | { type: 'Comma' }
  | { type: 'Equal' }
  | { type: 'Plus' }
  | { type: 'Minus' }
  | { type: 'Star' }
  | { type: 'Slash' }
  | { type: 'Eof' };

export interface Token {
  kind: TokenKind;
  line: number;
  col: number;
}

export interface CompileDiagnostic {
  stage: 'lexer' | 'parser' | 'ir';
  line: number;
  col: number;
  code: string;
  message: string;
}

export type BinOp = 'Add' | 'Sub' | 'Mul' | 'Div';

export interface Param {
  name: string;
  typeName: string | null;
}

export type Expr =
  | { kind: 'Int'; value: bigint }
  | { kind: 'Str'; value: string }
  | { kind: 'Ident'; name: string }
  | { kind: 'Call'; callee: string; args: Expr[] }
  | { kind: 'Binary'; left: Expr; op: BinOp; right: Expr };

export type Stmt =
  | { kind: 'FnDecl'; name: string; params: Param[]; returnType: string | null; body: Stmt[] }
  | { kind: 'VarDecl'; name: string; typeName: string | null; value: Expr }
  | { kind: 'Return'; value: Expr | null }
  | { kind: 'Expr'; value: Expr };

export interface Program {
  statements: Stmt[];
}

export const RIR_MAGIC = new Uint8Array([0x52, 0x4f, 0x52, 0x49]); // "RORI"
export const IR_VERSION = 1;
export const FLAG_DEFAULT = 0;
export const FLAG_STRIPPED = 1;

export const OP_CONST_INT = 0x01;
export const OP_CONST_STR = 0x02;
export const OP_LOAD_VAR = 0x03;
export const OP_STORE_VAR = 0x04;
export const OP_ADD = 0x05;
export const OP_SUB = 0x06;
export const OP_CALL = 0x07;
export const OP_RET = 0x08;
export const OP_MUL = 0x09;
export const OP_DIV = 0x0a;

const I64_MIN = -(1n << 63n);
const I64_MAX = (1n << 63n) - 1n;
const U64_MAX = (1n << 64n) - 1n;
const U64_MASK = U64_MAX;
const VALID_TYPES = new Set(['i', 'f64', 's', 'b', 't']);
const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder('utf-8', { fatal: true });

class CompilerError extends Error {
  readonly diagnostic: CompileDiagnostic;
  constructor(diagnostic: CompileDiagnostic) {
    super(`${diagnostic.stage} error at ${diagnostic.line}:${diagnostic.col}: ${diagnostic.message}`);
    this.diagnostic = diagnostic;
  }
}

export function encodeVarint(value: bigint | number, out: number[]): void {
  let v = typeof value === 'bigint' ? value : BigInt(value);
  if (v < 0n || v > U64_MAX) {
    throw new Error('varint value out of u64 range');
  }
  while (true) {
    let byte = Number(v & 0x7fn);
    v >>= 7n;
    if (v !== 0n) {
      byte |= 0x80;
    }
    out.push(byte);
    if (v === 0n) {
      break;
    }
  }
}

export function decodeVarint(bytes: Uint8Array, state: { offset: number }): bigint {
  let result = 0n;
  let shift = 0n;
  while (true) {
    if (state.offset >= bytes.length) {
      throw new Error('unexpected end of .rir stream: truncated varint');
    }
    const byte = bytes[state.offset++];
    if (shift === 63n && byte > 1) {
      throw new Error('varint overflows 64-bit unsigned integer');
    }
    result |= BigInt(byte & 0x7f) << shift;
    if ((byte & 0x80) === 0) {
      return result;
    }
    shift += 7n;
    if (shift > 63n) {
      throw new Error('varint overflows 64-bit unsigned integer');
    }
  }
}

export function encodeZigzag(value: bigint): bigint {
  return BigInt.asUintN(64, (value << 1n) ^ (value >> 63n));
}

export function decodeZigzag(value: bigint): bigint {
  const unsigned = BigInt.asUintN(64, value);
  const half = unsigned >> 1n;
  const signMask = -BigInt.asIntN(64, unsigned & 1n);
  return BigInt.asIntN(64, half ^ signMask);
}

function isAsciiDigit(ch: string): boolean {
  const code = ch.charCodeAt(0);
  return code >= 48 && code <= 57;
}

function isAsciiAlpha(ch: string): boolean {
  const code = ch.charCodeAt(0);
  return (code >= 65 && code <= 90) || (code >= 97 && code <= 122);
}

export function tokenize(source: string): Token[] {
  const chars = Array.from(source);
  let pos = 0;
  let line = 1;
  let col = 1;

  const peek = (): string | undefined => chars[pos];
  const peekNext = (): string | undefined => chars[pos + 1];
  const advance = (): string | undefined => {
    const ch = chars[pos];
    if (ch === undefined) return undefined;
    pos++;
    if (ch === '\n') {
      line++;
      col = 1;
    } else {
      col++;
    }
    return ch;
  };

  const skipWhitespaceAndComments = () => {
    while (true) {
      const ch = peek();
      if (ch === ' ' || ch === '\t' || ch === '\r' || ch === '\n') {
        advance();
      } else if (ch === '/' && peekNext() === '/') {
        while (true) {
          const c = advance();
          if (c === undefined || c === '\n') break;
        }
      } else {
        break;
      }
    }
  };

  const lexString = (startLine: number, startCol: number): string => {
    let value = '';
    while (true) {
      const ch = advance();
      if (ch === undefined) {
        throw new CompilerError({
          stage: 'lexer',
          line: startLine,
          col: startCol,
          code: 'RORN-LEX-001',
          message: 'unterminated string literal',
        });
      }
      if (ch === '"') return value;
      if (ch === '\\') {
        const escLine = line;
        const escCol = col;
        const esc = advance();
        if (esc === undefined) {
          throw new CompilerError({
            stage: 'lexer',
            line: startLine,
            col: startCol,
            code: 'RORN-LEX-001',
            message: 'unterminated string literal',
          });
        }
        if (esc === '"') value += '"';
        else if (esc === '\\') value += '\\';
        else if (esc === 'n') value += '\n';
        else if (esc === 'r') value += '\r';
        else if (esc === 't') value += '\t';
        else {
          throw new CompilerError({
            stage: 'lexer',
            line: escLine,
            col: escCol,
            code: 'RORN-LEX-002',
            message: `unknown escape sequence '\\${esc}'`,
          });
        }
      } else if (ch === '\n') {
        throw new CompilerError({
          stage: 'lexer',
          line: startLine,
          col: startCol,
          code: 'RORN-LEX-003',
          message: 'unterminated string literal before newline',
        });
      } else {
        value += ch;
      }
    }
  };

  const tokens: Token[] = [];
  while (true) {
    skipWhitespaceAndComments();
    const startLine = line;
    const startCol = col;
    const ch = advance();
    if (ch === undefined) {
      tokens.push({ kind: { type: 'Eof' }, line: startLine, col: startCol });
      return tokens;
    }

    let kind: TokenKind;
    switch (ch) {
      case '(':
        kind = { type: 'LParen' };
        break;
      case ')':
        kind = { type: 'RParen' };
        break;
      case '{':
        kind = { type: 'LBrace' };
        break;
      case '}':
        kind = { type: 'RBrace' };
        break;
      case ':':
        kind = { type: 'Colon' };
        break;
      case ';':
        kind = { type: 'Semicolon' };
        break;
      case ',':
        kind = { type: 'Comma' };
        break;
      case '=':
        kind = { type: 'Equal' };
        break;
      case '+':
        kind = { type: 'Plus' };
        break;
      case '-':
        kind = { type: 'Minus' };
        break;
      case '*':
        kind = { type: 'Star' };
        break;
      case '/':
        kind = { type: 'Slash' };
        break;
      case '"':
        kind = { type: 'Str', value: lexString(startLine, startCol) };
        break;
      default:
        if (isAsciiDigit(ch)) {
          let text = ch;
          while (peek() !== undefined && isAsciiDigit(peek()!)) {
            text += advance()!;
          }
          const parsed = BigInt(text);
          if (parsed > I64_MAX) {
            throw new CompilerError({
              stage: 'lexer',
              line: startLine,
              col: startCol,
              code: 'RORN-LEX-004',
              message: `invalid integer literal '${text}'`,
            });
          }
          kind = { type: 'Int', value: parsed };
        } else if (isAsciiAlpha(ch) || ch === '_') {
          let ident = ch;
          while (peek() !== undefined && (isAsciiAlpha(peek()!) || isAsciiDigit(peek()!) || peek() === '_')) {
            ident += advance()!;
          }
          if (ident === 'f') kind = { type: 'Fn' };
          else if (ident === 'v') kind = { type: 'Var' };
          else if (ident === 'r') kind = { type: 'Return' };
          else kind = { type: 'Ident', value: ident };
        } else {
          throw new CompilerError({
            stage: 'lexer',
            line: startLine,
            col: startCol,
            code: 'RORN-LEX-005',
            message: `unexpected character '${ch}'`,
          });
        }
        break;
    }

    tokens.push({ kind, line: startLine, col: startCol });
  }
}

export function parseProgram(tokens: Token[]): Program {
  const list = tokens.length > 0 ? tokens : [{ kind: { type: 'Eof' } as TokenKind, line: 1, col: 1 }];
  let pos = 0;

  const peek = (): Token => list[Math.min(pos, list.length - 1)];
  const advance = (): Token => {
    const tok = peek();
    if (pos < list.length - 1) pos++;
    return tok;
  };
  const errAt = (tok: Token, code: string, message: string): never => {
    throw new CompilerError({ stage: 'parser', line: tok.line, col: tok.col, code, message });
  };
  const expectIdent = (ctx: string): string => {
    const tok = peek();
    if (tok.kind.type === 'Ident') {
      advance();
      return tok.kind.value;
    }
    return errAt(tok, 'RORN-PARSE-001', `expected identifier for ${ctx}, found ${tok.kind.type}`);
  };
  const expectPunct = (type: TokenKind['type'], display: string): void => {
    const tok = peek();
    if (tok.kind.type === type) {
      advance();
      return;
    }
    errAt(tok, 'RORN-PARSE-002', `expected '${display}', found ${tok.kind.type}`);
  };
  const parseType = (): string => {
    const tok = peek();
    const name = expectIdent('type annotation');
    if (!VALID_TYPES.has(name)) {
      errAt(tok, 'RORN-PARSE-003', `unknown type '${name}'; expected one of: i, f64, s, b, t`);
    }
    return name;
  };

  const parseStmt = (depth: number): Stmt => {
    if (depth > 256) {
      errAt(peek(), 'RORN-PARSE-004', 'maximum nesting depth exceeded');
    }
    const t = peek().kind.type;
    if (t === 'Fn') return parseFnDecl(depth + 1);
    if (t === 'Var') return parseVarDecl(depth + 1);
    if (t === 'Return') return parseReturnStmt(depth + 1);
    const expr = parseExpr(depth + 1);
    expectPunct('Semicolon', ';');
    return { kind: 'Expr', value: expr };
  };

  const parseBlock = (depth: number): Stmt[] => {
    expectPunct('LBrace', '{');
    const stmts: Stmt[] = [];
    while (peek().kind.type !== 'RBrace' && peek().kind.type !== 'Eof') {
      stmts.push(parseStmt(depth + 1));
    }
    expectPunct('RBrace', '}');
    return stmts;
  };

  const parseFnDecl = (depth: number): Stmt => {
    advance();
    const name = expectIdent('function name');
    expectPunct('LParen', '(');
    const params: Param[] = [];
    if (peek().kind.type !== 'RParen') {
      while (true) {
        const paramName = expectIdent('parameter name');
        let typeName: string | null = null;
        if (peek().kind.type === 'Colon') {
          advance();
          typeName = parseType();
        }
        params.push({ name: paramName, typeName });
        if (peek().kind.type === 'Comma') {
          advance();
          if (peek().kind.type === 'RParen') break;
        } else {
          break;
        }
      }
    }
    expectPunct('RParen', ')');
    let returnType: string | null = null;
    if (peek().kind.type === 'Colon') {
      advance();
      returnType = parseType();
    }
    const body = parseBlock(depth + 1);
    return { kind: 'FnDecl', name, params, returnType, body };
  };

  const parseVarDecl = (depth: number): Stmt => {
    advance();
    const name = expectIdent('variable name');
    let typeName: string | null = null;
    if (peek().kind.type === 'Colon') {
      advance();
      typeName = parseType();
    }
    expectPunct('Equal', '=');
    const value = parseExpr(depth + 1);
    expectPunct('Semicolon', ';');
    return { kind: 'VarDecl', name, typeName, value };
  };

  const parseReturnStmt = (depth: number): Stmt => {
    advance();
    if (peek().kind.type === 'Semicolon') {
      advance();
      return { kind: 'Return', value: null };
    }
    const value = parseExpr(depth + 1);
    expectPunct('Semicolon', ';');
    return { kind: 'Return', value };
  };

  const parseExpr = (depth: number): Expr => parseAdditive(depth);

  const parseAdditive = (depth: number): Expr => {
    let left = parseMultiplicative(depth);
    while (true) {
      const t = peek().kind.type;
      let op: BinOp | null = null;
      if (t === 'Plus') op = 'Add';
      else if (t === 'Minus') op = 'Sub';
      if (!op) break;
      advance();
      const right = parseMultiplicative(depth);
      left = { kind: 'Binary', left, op, right };
    }
    return left;
  };

  const parseMultiplicative = (depth: number): Expr => {
    let left = parsePrimary(depth);
    while (true) {
      const t = peek().kind.type;
      let op: BinOp | null = null;
      if (t === 'Star') op = 'Mul';
      else if (t === 'Slash') op = 'Div';
      if (!op) break;
      advance();
      const right = parsePrimary(depth);
      left = { kind: 'Binary', left, op, right };
    }
    return left;
  };

  const parsePrimary = (depth: number): Expr => {
    if (depth > 256) {
      errAt(peek(), 'RORN-PARSE-004', 'maximum expression nesting depth exceeded');
    }
    const tok = peek();
    if (tok.kind.type === 'Int') {
      advance();
      return { kind: 'Int', value: tok.kind.value };
    }
    if (tok.kind.type === 'Str') {
      advance();
      return { kind: 'Str', value: tok.kind.value };
    }
    if (tok.kind.type === 'Ident') {
      const name = tok.kind.value;
      advance();
      if (peek().kind.type === 'LParen') {
        expectPunct('LParen', '(');
        const args: Expr[] = [];
        if (peek().kind.type !== 'RParen') {
          while (true) {
            args.push(parseExpr(depth + 1));
            if (peek().kind.type === 'Comma') advance();
            else break;
          }
        }
        expectPunct('RParen', ')');
        return { kind: 'Call', callee: name, args };
      }
      return { kind: 'Ident', name };
    }
    if (tok.kind.type === 'Minus') {
      advance();
      const rhs = parsePrimary(depth + 1);
      if (rhs.kind === 'Int') {
        const neg = -rhs.value;
        if (neg >= I64_MIN && neg <= I64_MAX) {
          return { kind: 'Int', value: neg };
        }
      }
      return { kind: 'Binary', left: { kind: 'Int', value: 0n }, op: 'Sub', right: rhs };
    }
    if (tok.kind.type === 'LParen') {
      advance();
      const expr = parseExpr(depth + 1);
      expectPunct('RParen', ')');
      return expr;
    }
    return errAt(tok, 'RORN-PARSE-005', `expected expression, found ${tok.kind.type}`);
  };

  const statements: Stmt[] = [];
  while (peek().kind.type !== 'Eof') {
    statements.push(parseStmt(0));
  }
  return { statements };
}

export class SymbolTable {
  readonly entries: string[] = [];
  private readonly lookup = new Map<string, number>();

  intern(value: string): number {
    const existing = this.lookup.get(value);
    if (existing !== undefined) return existing;
    const idx = this.entries.length;
    this.entries.push(value);
    this.lookup.set(value, idx);
    return idx;
  }
}

export interface CompiledRir {
  bytes: Uint8Array;
  symbols: string[];
  codeOffset: number;
  codeBytes: number;
  flags: number;
  opCount: number;
}

export function compileToRir(program: Program, stripDebug: boolean): CompiledRir {
  const symbols = new SymbolTable();
  const varSlots = new Map<string, number>();
  let nextSlot = 0;
  let opCount = 0;
  const code: number[] = [];

  const slotFor = (name: string): number => {
    const existing = varSlots.get(name);
    if (existing !== undefined) return existing;
    const slot = nextSlot++;
    varSlots.set(name, slot);
    if (!stripDebug) {
      symbols.intern(name);
    }
    return slot;
  };

  const encodeExpr = (expr: Expr): void => {
    if (expr.kind === 'Int') {
      code.push(OP_CONST_INT);
      encodeVarint(encodeZigzag(expr.value) & U64_MASK, code);
      opCount++;
    } else if (expr.kind === 'Str') {
      const idx = symbols.intern(expr.value);
      code.push(OP_CONST_STR);
      encodeVarint(idx, code);
      opCount++;
    } else if (expr.kind === 'Ident') {
      const slot = slotFor(expr.name);
      code.push(OP_LOAD_VAR);
      encodeVarint(slot, code);
      opCount++;
    } else if (expr.kind === 'Call') {
      for (const arg of expr.args) encodeExpr(arg);
      const fnIdx = symbols.intern(expr.callee);
      code.push(OP_CALL);
      encodeVarint(fnIdx, code);
      encodeVarint(expr.args.length, code);
      opCount++;
    } else {
      encodeExpr(expr.left);
      encodeExpr(expr.right);
      if (expr.op === 'Add') code.push(OP_ADD);
      else if (expr.op === 'Sub') code.push(OP_SUB);
      else if (expr.op === 'Mul') code.push(OP_MUL);
      else code.push(OP_DIV);
      opCount++;
    }
  };

  const encodeStmt = (stmt: Stmt): void => {
    if (stmt.kind === 'FnDecl') {
      for (const param of stmt.params) slotFor(param.name);
      for (const inner of stmt.body) encodeStmt(inner);
    } else if (stmt.kind === 'VarDecl') {
      encodeExpr(stmt.value);
      const slot = slotFor(stmt.name);
      code.push(OP_STORE_VAR);
      encodeVarint(slot, code);
      opCount++;
    } else if (stmt.kind === 'Return') {
      if (stmt.value) encodeExpr(stmt.value);
      code.push(OP_RET);
      opCount++;
    } else {
      encodeExpr(stmt.value);
    }
  };

  for (const stmt of program.statements) encodeStmt(stmt);

  const flags = stripDebug ? FLAG_STRIPPED : FLAG_DEFAULT;
  const out: number[] = [];
  out.push(RIR_MAGIC[0], RIR_MAGIC[1], RIR_MAGIC[2], RIR_MAGIC[3]);
  out.push(IR_VERSION & 0xff, (IR_VERSION >> 8) & 0xff);
  out.push(flags & 0xff, (flags >> 8) & 0xff);

  encodeVarint(symbols.entries.length, out);
  for (const entry of symbols.entries) {
    const encoded = textEncoder.encode(entry);
    encodeVarint(encoded.length, out);
    for (const byte of encoded) out.push(byte);
  }

  const codeOffset = out.length;
  for (const byte of code) out.push(byte);

  return {
    bytes: new Uint8Array(out),
    symbols: symbols.entries,
    codeOffset,
    codeBytes: code.length,
    flags,
    opCount,
  };
}

export function decodeHeaderAndSymbols(bytes: Uint8Array): {
  header: { version: number; flags: number };
  symbols: string[];
  stream: Uint8Array;
} {
  if (bytes.length < 8) {
    throw new Error('header requires 8 bytes');
  }
  for (let i = 0; i < 4; i++) {
    if (bytes[i] !== RIR_MAGIC[i]) {
      throw new Error("invalid .rir magic bytes (expected 'RORI')");
    }
  }
  const version = bytes[4] | (bytes[5] << 8);
  if (version !== IR_VERSION) {
    throw new Error(`unsupported .rir version: ${version}`);
  }
  const flags = bytes[6] | (bytes[7] << 8);
  const state = { offset: 8 };
  const count = decodeVarint(bytes, state);
  const symbols: string[] = [];
  for (let i = 0n; i < count; i++) {
    const lenBig = decodeVarint(bytes, state);
    const len = Number(lenBig);
    if (!Number.isSafeInteger(len) || state.offset + len > bytes.length) {
      throw new Error('unexpected end of .rir stream: truncated symbol entry');
    }
    const slice = bytes.subarray(state.offset, state.offset + len);
    symbols.push(textDecoder.decode(slice));
    state.offset += len;
  }
  return {
    header: { version, flags },
    symbols,
    stream: bytes.subarray(state.offset),
  };
}

type CType = 'long long' | 'double' | 'const char*' | 'int' | 'double*';

function rornToCType(typeName: string | null): CType {
  if (typeName === 'i') return 'long long';
  if (typeName === 'f64') return 'double';
  if (typeName === 's') return 'const char*';
  if (typeName === 'b') return 'int';
  if (typeName === 't') return 'double*';
  return 'long long';
}

function escapeCString(input: string): string {
  return input
    .replace(/\\/g, '\\\\')
    .replace(/"/g, '\\"')
    .replace(/\n/g, '\\n')
    .replace(/\r/g, '\\r')
    .replace(/\t/g, '\\t');
}

export function emitC(program: Program): string {
  let out = '#include <stdio.h>\n';
  const fnDecls: Extract<Stmt, { kind: 'FnDecl' }>[] = [];
  const topLevel: Stmt[] = [];
  let hasMain = false;

  for (const stmt of program.statements) {
    if (stmt.kind === 'FnDecl') {
      if (stmt.name === 'main') hasMain = true;
      fnDecls.push(stmt);
    } else {
      topLevel.push(stmt);
    }
  }

  const inferType = (expr: Expr, env: Map<string, CType>): CType => {
    if (expr.kind === 'Int') return 'long long';
    if (expr.kind === 'Str') return 'const char*';
    if (expr.kind === 'Ident') return env.get(expr.name) ?? 'long long';
    return 'long long';
  };

  const renderExpr = (expr: Expr, env: Map<string, CType>): string => {
    if (expr.kind === 'Int') return expr.value.toString();
    if (expr.kind === 'Str') return `"${escapeCString(expr.value)}"`;
    if (expr.kind === 'Ident') return expr.name;
    if (expr.kind === 'Call' && expr.callee === 'print') {
      if (expr.args.length === 0) return 'printf("\\n")';
      const fmts: string[] = [];
      const args: string[] = [];
      for (const arg of expr.args) {
        const ty = inferType(arg, env);
        const rendered = renderExpr(arg, env);
        if (ty === 'const char*') {
          fmts.push('%s');
          args.push(rendered);
        } else if (ty === 'double') {
          fmts.push('%f');
          args.push(`(double)(${rendered})`);
        } else if (ty === 'double*') {
          fmts.push('%p');
          args.push(`(void*)(${rendered})`);
        } else {
          fmts.push('%lld');
          args.push(`(long long)(${rendered})`);
        }
      }
      return `printf("${fmts.join(' ')}\\n", ${args.join(', ')})`;
    }
    if (expr.kind === 'Call') {
      return `${expr.callee}(${expr.args.map((a) => renderExpr(a, env)).join(', ')})`;
    }
    const op = expr.op === 'Add' ? '+' : expr.op === 'Sub' ? '-' : expr.op === 'Mul' ? '*' : '/';
    return `(${renderExpr(expr.left, env)} ${op} ${renderExpr(expr.right, env)})`;
  };

  const renderStmt = (stmt: Stmt, env: Map<string, CType>, indent: number): string => {
    const pad = '    '.repeat(indent);
    if (stmt.kind === 'FnDecl') return renderFunction(stmt);
    if (stmt.kind === 'VarDecl') {
      const ty = stmt.typeName ? rornToCType(stmt.typeName) : inferType(stmt.value, env);
      const rendered = renderExpr(stmt.value, env);
      env.set(stmt.name, ty);
      return `${pad}${ty} ${stmt.name} = ${rendered};\n`;
    }
    if (stmt.kind === 'Return') {
      return stmt.value ? `${pad}return ${renderExpr(stmt.value, env)};\n` : `${pad}return;\n`;
    }
    return `${pad}${renderExpr(stmt.value, env)};\n`;
  };

  const renderFunction = (fn: Extract<Stmt, { kind: 'FnDecl' }>): string => {
    const retC = fn.name === 'main' && !fn.returnType ? 'int' : rornToCType(fn.returnType);
    const env = new Map<string, CType>();
    const paramsC =
      fn.params.length === 0
        ? 'void'
        : fn.params
            .map((p) => {
              const ty = rornToCType(p.typeName);
              env.set(p.name, ty);
              return `${ty} ${p.name}`;
            })
            .join(', ');
    let body = `${retC} ${fn.name}(${paramsC}) {\n`;
    for (const stmt of fn.body) body += renderStmt(stmt, env, 1);
    body += '}\n';
    return body;
  };

  for (const fn of fnDecls) {
    out += '\n' + renderFunction(fn);
  }

  if (topLevel.length > 0 && !hasMain) {
    out += '\nint main(void) {\n';
    const env = new Map<string, CType>();
    for (const stmt of topLevel) out += renderStmt(stmt, env, 1);
    out += '    return 0;\n}\n';
  }

  return out;
}

export interface CompileResult {
  ok: boolean;
  sourceBytes: number;
  rirDefaultBytes: number;
  rirStrippedBytes: number;
  cBytes: number;
  savedPct: number;
  tokenCount: number;
  statementCount: number;
  symbols: string[];
  codeOffset: number;
  codeBytes: number;
  opCount: number;
  rirBytes: Uint8Array;
  rirFlags: number;
  cCode: string;
  diagnostics: CompileDiagnostic[];
}

export function compileSource(source: string, stripDebug: boolean): CompileResult {
  const sourceBytes = textEncoder.encode(source).length;
  try {
    const tokens = tokenize(source);
    const program = parseProgram(tokens);
    const rirDefault = compileToRir(program, false);
    const rirStripped = compileToRir(program, true);
    const selected = stripDebug ? rirStripped : rirDefault;
    const cCode = emitC(program);
    const cBytes = textEncoder.encode(cCode).length;
    const savedPct = sourceBytes > 0 ? ((sourceBytes - selected.bytes.length) / sourceBytes) * 100 : 0;

    return {
      ok: true,
      sourceBytes,
      rirDefaultBytes: rirDefault.bytes.length,
      rirStrippedBytes: rirStripped.bytes.length,
      cBytes,
      savedPct,
      tokenCount: Math.max(0, tokens.length - 1),
      statementCount: program.statements.length,
      symbols: selected.symbols,
      codeOffset: selected.codeOffset,
      codeBytes: selected.codeBytes,
      opCount: selected.opCount,
      rirBytes: selected.bytes,
      rirFlags: selected.flags,
      cCode,
      diagnostics: [],
    };
  } catch (err) {
    const diag: CompileDiagnostic =
      err instanceof CompilerError
        ? err.diagnostic
        : {
            stage: 'ir',
            line: 1,
            col: 1,
            code: 'RORN-INT-001',
            message: err instanceof Error ? err.message : String(err),
          };
    return {
      ok: false,
      sourceBytes,
      rirDefaultBytes: 0,
      rirStrippedBytes: 0,
      cBytes: 0,
      savedPct: 0,
      tokenCount: 0,
      statementCount: 0,
      symbols: [],
      codeOffset: 0,
      codeBytes: 0,
      opCount: 0,
      rirBytes: new Uint8Array(),
      rirFlags: stripDebug ? FLAG_STRIPPED : FLAG_DEFAULT,
      cCode: '',
      diagnostics: [diag],
    };
  }
}

export interface HexRow {
  offset: string;
  hex: Array<{ byte: string; region: 'header' | 'symbols' | 'code' }>;
  ascii: string;
}

export function formatHexRows(bytes: Uint8Array, codeOffset: number): HexRow[] {
  const rows: HexRow[] = [];
  for (let i = 0; i < bytes.length; i += 16) {
    const hex: HexRow['hex'] = [];
    let ascii = '';
    for (let j = 0; j < 16; j++) {
      const idx = i + j;
      if (idx >= bytes.length) break;
      const b = bytes[idx];
      const region: 'header' | 'symbols' | 'code' =
        idx < 8 ? 'header' : idx < codeOffset ? 'symbols' : 'code';
      hex.push({ byte: b.toString(16).padStart(2, '0').toUpperCase(), region });
      ascii += b >= 32 && b <= 126 ? String.fromCharCode(b) : '.';
    }
    rows.push({
      offset: i.toString(16).padStart(4, '0').toUpperCase(),
      hex,
      ascii,
    });
  }
  return rows;
}
