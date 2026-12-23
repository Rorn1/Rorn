# Rorn Binary IR Format (`.rir`) — Version 1

The `.rir` format is a compact, self-contained binary intermediate representation for Rorn (`.ror`). It uses unsigned LEB128 varints, slot-indexed local variables, and a deduplicated UTF-8 symbol table so repeated identifiers and string constants never bloat output size.

## Binary Layout

```
+------------------------------------------+
| Header (8 bytes)                         |
+------------------------------------------+
| Compact Symbol Table (variable)          |
+------------------------------------------+
| Instruction Stream (variable)            |
+------------------------------------------+
```

All fixed-width integers are **little-endian**.

---

## 1. Header (8 bytes)

| Offset | Size | Field   | Description |
|--------|------|---------|-------------|
| 0      | 4    | Magic   | ASCII `RORI` (`0x52 0x4F 0x52 0x49`) |
| 4      | 2    | Version | `u16` little-endian format version (`1`) |
| 6      | 2    | Flags   | `u16` little-endian bitfield (`0` = default, `1` = stripped) |

Readers MUST reject files whose magic bytes do not equal `[0x52, 0x4F, 0x52, 0x49]` or whose version is unsupported.

---

## 2. Varint Encoding

### Unsigned LEB128 (`varint`)

Each byte stores 7 payload bits in bits `0..=6`. Bit `7` (`0x80`) is set when more bytes follow and cleared on the final byte. Multi-byte values are encoded least-significant group first.

Examples:
- `0` -> `0x00` (1 byte)
- `127` -> `0x7F` (1 byte)
- `128` -> `0x80 0x01` (2 bytes)

### Signed Integers (ZigZag + LEB128)

Signed 64-bit integer literals (`CONST_INT`) are mapped to unsigned 64-bit values using ZigZag encoding before LEB128 encoding so small negative values also fit in 1 byte:

```text
encode_zigzag(n) = ((n << 1) ^ (n >> 63)) as u64
decode_zigzag(u) = ((u >> 1) as i64) ^ -((u & 1) as i64)
```

---

## 3. Compact Symbol Table

| Field | Encoding | Description |
|-------|----------|-------------|
| `count` | `varint` | Number of unique entries in the table |
| `entries[0..count]` | Repeated | Each entry is `byte_len: varint` followed by `byte_len` UTF-8 bytes |

Every string literal and function callee name is interned once. When `strip_debug` is `false` (`flags = 0`), variable names are also interned for debugging. When `strip_debug` is `true` (`flags = 1`), variable names are omitted and only numeric slots appear in `LOAD_VAR`/`STORE_VAR`.

---

## 4. Instruction Stream

The instruction stream follows immediately after the symbol table and continues until EOF. Each instruction begins with a 1-byte opcode followed by zero or more varint operands.

| Opcode | Mnemonic    | Operands | Stack Effect / Semantics |
|--------|-------------|----------|--------------------------|
| `0x01` | `CONST_INT` | `[val: varint]` | Push ZigZag-decoded `i64` integer constant onto the stack. |
| `0x02` | `CONST_STR` | `[sym_idx: varint]` | Push string constant from symbol table at `sym_idx`. |
| `0x03` | `LOAD_VAR`  | `[slot: varint]` | Load value from local variable slot `slot` and push it. |
| `0x04` | `STORE_VAR` | `[slot: varint]` | Pop top value and store it into local variable slot `slot`. |
| `0x05` | `ADD`       | *(none)* | Pop `rhs`, pop `lhs`, push `lhs + rhs`. |
| `0x06` | `SUB`       | *(none)* | Pop `rhs`, pop `lhs`, push `lhs - rhs`. |
| `0x07` | `CALL`      | `[fn_idx: varint] [argc: varint]` | Pop `argc` arguments (in call order), invoke symbol `fn_idx`, push return value. |
| `0x08` | `RET`       | *(none)* | Return from current frame (with top of stack if present). |

### Extended Arithmetic Opcodes

| Opcode | Mnemonic | Operands | Stack Effect / Semantics |
|--------|----------|----------|--------------------------|
| `0x09` | `MUL`    | *(none)* | Pop `rhs`, pop `lhs`, push `lhs * rhs`. |
| `0x0A` | `DIV`    | *(none)* | Pop `rhs`, pop `lhs`, push `lhs / rhs`. |
| `0x0B` | `TRY`    | *(none)* | Pop a tagged `Option` or `Result`; push its success payload, or return the original `None`/`Err` value from the current frame. |

### Phase 34 Control-Flow and Closure Opcodes

The version-1 header and symbol table are unchanged. Branch offsets are absolute
byte offsets from the start of the instruction stream, encoded in fixed-width
ten-byte unsigned LEB128 operands so branch targets can be patched without
changing the encoded instruction size.

| Opcode | Mnemonic | Operands | Semantics |
|--------|----------|----------|-----------|
| `0x0C` | `JUMP` | `[target: uLEB128-10]` | Transfer to the absolute instruction-stream target. |
| `0x0D` | `JUMP_IF_FALSE` | `[target: uLEB128-10]` | Pop a boolean; jump when false. |
| `0x0E` | `MATCH_TAG` | `[variant_sym: varint]` | Test the current tagged enum against a variant symbol. |
| `0x0F` | `MAKE_CLOSURE` | `[fn_sym] [argc] [capture_count] ([capture_slot] [capture_mode])*` | Create a closure with a lifted function; mode `0` is by-value, `1` by-reference, `2` move. |
| `0x10` | `RANGE` | `[inclusive: varint]` | Construct or advance an integer range. |
| `0x11`–`0x16` | `EQ`, `NE`, `LT`, `LE`, `GT`, `GE` | *(none)* | Compare the top two values and push a boolean. |
| `0x17`–`0x18` | `AND`, `OR` | *(none)* | Combine the top two booleans. |
| `0x19` | `CLOSURE_BODY` | `[fn_sym] [argc] [capture_count] [capture_modes...]` | Begin a lifted closure body, terminated by `RET`. |
| `0x1A` | `MAKE_TUPLE` | `[count: varint]` | Pop `count` values and push a tuple. |
| `0x1B` | `MATCH_TUPLE` | `[count: varint]` | Match a tuple of the specified arity. |
| `0x1C` | `MATCH_FIELD` | `[field_sym: varint]` | Select a named struct field for nested pattern testing. |

Match arms and loop bodies use conditional and unconditional jumps; closure
capture slot order is deterministic and follows sorted capture names.

---

## 5. Example: `examples/hello.ror`

Source (58 bytes):
```ror
f main() {
  v msg = "Hello Rorn";
  print(msg);
  r 0;
}
```

### Default Mode (`flags = 0`, 42 bytes)
- **Header (8 bytes):** `52 4F 52 49 01 00 00 00`
- **Symbol Table (22 bytes):** `03`, `[0]` `"Hello Rorn"`, `[1]` `"msg"`, `[2]` `"print"`
- **Instruction Stream (12 bytes):** `02 00` (`CONST_STR 0`), `04 00` (`STORE_VAR slot 0`), `03 00` (`LOAD_VAR slot 0`), `07 02 01` (`CALL 2, argc=1`), `01 00` (`CONST_INT 0`), `08` (`RET`)

### Stripped Mode (`flags = 1`, 38 bytes)
- **Header (8 bytes):** `52 4F 52 49 01 00 01 00`
- **Symbol Table (18 bytes):** `02`, `[0]` `"Hello Rorn"`, `[1]` `"print"`
- **Instruction Stream (12 bytes):** `02 00`, `04 00`, `03 00`, `07 01 01`, `01 00`, `08`
