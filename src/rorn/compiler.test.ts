import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
  compileSource,
  compileToRir,
  decodeHeaderAndSymbols,
  decodeVarint,
  decodeZigzag,
  emitC,
  encodeVarint,
  encodeZigzag,
  FLAG_DEFAULT,
  FLAG_STRIPPED,
  IR_VERSION,
  OP_ADD,
  OP_CONST_INT,
  OP_DIV,
  OP_MUL,
  OP_RET,
  OP_STORE_VAR,
  OP_SUB,
  parseProgram,
  RIR_MAGIC,
  SymbolTable,
  tokenize,
} from './compiler.ts';

const HELLO_ROR = 'f main() {\n  v msg = "Hello Rorn";\n  print(msg);\n  r 0;\n}\n';

describe('rorn compiler mirror', () => {
  it('tokenizes variable declaration exactly', () => {
    const tokens = tokenize('v msg = "Hi";');
    assert.deepEqual(
      tokens.map((t) => t.kind),
      [
        { type: 'Var' },
        { type: 'Ident', value: 'msg' },
        { type: 'Equal' },
        { type: 'Str', value: 'Hi' },
        { type: 'Semicolon' },
        { type: 'Eof' },
      ],
    );
  });

  it('compiles hello.ror to exact 42-byte default and 38-byte stripped .rir', () => {
    const program = parseProgram(tokenize(HELLO_ROR));
    const def = compileToRir(program, false);
    const stripped = compileToRir(program, true);
    const cCode = emitC(program);

    assert.equal(HELLO_ROR.length, 58);
    assert.equal(def.bytes.length, 42);
    assert.equal(stripped.bytes.length, 38);
    assert.deepEqual(def.bytes.subarray(0, 4), RIR_MAGIC);

    const decodedDef = decodeHeaderAndSymbols(def.bytes);
    assert.equal(decodedDef.header.version, IR_VERSION);
    assert.equal(decodedDef.header.flags, FLAG_DEFAULT);
    assert.deepEqual(decodedDef.symbols, ['Hello Rorn', 'msg', 'print']);

    const decodedStrip = decodeHeaderAndSymbols(stripped.bytes);
    assert.equal(decodedStrip.header.flags, FLAG_STRIPPED);
    assert.deepEqual(decodedStrip.symbols, ['Hello Rorn', 'print']);

    assert.ok(cCode.includes('#include <stdio.h>'));
    assert.ok(cCode.includes('printf("%s\\n", msg);'));
  });

  it('round-trips LEB128 varints and ZigZag 64-bit values', () => {
    const unsigned = [0n, 1n, 127n, 128n, 300n, 16384n, 1000000n, (1n << 64n) - 1n];
    for (const val of unsigned) {
      const buf: number[] = [];
      encodeVarint(val, buf);
      const state = { offset: 0 };
      const decoded = decodeVarint(new Uint8Array(buf), state);
      assert.equal(decoded, val);
      assert.equal(state.offset, buf.length);
    }

    const signed = [-(1n << 63n), -1000000n, -64n, -1n, 0n, 1n, 64n, 1000000n, (1n << 63n) - 1n];
    for (const val of signed) {
      assert.equal(decodeZigzag(encodeZigzag(val)), val);
    }
  });

  it('deduplicates symbols in insertion order', () => {
    const table = new SymbolTable();
    assert.equal(table.intern('msg'), 0);
    assert.equal(table.intern('print'), 1);
    assert.equal(table.intern('msg'), 0);
    assert.equal(table.entries.length, 2);
  });

  it('preserves operator precedence in IR and C codegen', () => {
    const src = 'f main() { v x: i = 2 + 3 * 4 - 8 / 2; print(x); r x; }';
    const program = parseProgram(tokenize(src));
    const rir = compileToRir(program, false);
    const decoded = decodeHeaderAndSymbols(rir.bytes);

    for (const op of [OP_CONST_INT, OP_STORE_VAR, OP_MUL, OP_DIV, OP_ADD, OP_SUB, OP_RET]) {
      assert.ok(decoded.stream.includes(op), `expected opcode 0x${op.toString(16)}`);
    }

    const cCode = emitC(program);
    assert.ok(cCode.includes('long long x = ((2 + (3 * 4)) - (8 / 2));'));
    assert.ok(cCode.includes('printf("%lld\\n", (long long)(x));'));
  });

  it('reports line and column diagnostics on malformed inputs', () => {
    const res = compileSource('v x = "unterminated', false);
    assert.equal(res.ok, false);
    assert.equal(res.diagnostics[0].stage, 'lexer');
    assert.equal(res.diagnostics[0].line, 1);
    assert.equal(res.diagnostics[0].col, 7);
  });
});
