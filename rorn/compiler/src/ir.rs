use crate::ast::{BinOp, Expr, Program, Stmt};
use std::collections::HashMap;
use std::fmt;

pub const MAGIC: [u8; 4] = [0x52, 0x4F, 0x52, 0x49]; // "RORI"
pub const IR_VERSION: u16 = 1;
pub const FLAG_DEFAULT: u16 = 0;
pub const FLAG_STRIPPED: u16 = 1;

pub const OP_CONST_INT: u8 = 0x01;
pub const OP_CONST_STR: u8 = 0x02;
pub const OP_LOAD_VAR: u8 = 0x03;
pub const OP_STORE_VAR: u8 = 0x04;
pub const OP_ADD: u8 = 0x05;
pub const OP_SUB: u8 = 0x06;
pub const OP_CALL: u8 = 0x07;
pub const OP_RET: u8 = 0x08;
pub const OP_MUL: u8 = 0x09;
pub const OP_DIV: u8 = 0x0A;
pub const OP_TRY: u8 = 0x0B;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IrHeader {
    pub version: u16,
    pub flags: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IrError {
    InvalidMagic,
    UnsupportedVersion(u16),
    UnsupportedFlags(u16),
    UnexpectedEof(&'static str),
    VarintOverflow,
    InvalidUtf8,
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IrError::InvalidMagic => write!(f, "invalid .rir magic bytes (expected 'RORI')"),
            IrError::UnsupportedVersion(v) => write!(f, "unsupported .rir version: {}", v),
            IrError::UnsupportedFlags(flags) => write!(f, "unsupported .rir flags: {}", flags),
            IrError::UnexpectedEof(ctx) => write!(f, "unexpected end of .rir stream: {}", ctx),
            IrError::VarintOverflow => write!(f, "varint overflows 64-bit unsigned integer"),
            IrError::InvalidUtf8 => write!(f, "symbol table entry contains invalid UTF-8"),
        }
    }
}

impl std::error::Error for IrError {}

/// Encodes an unsigned 64-bit integer using LEB128 varint encoding.
pub fn encode_varint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

/// Decodes an unsigned 64-bit LEB128 varint, advancing `offset`.
pub fn decode_varint(bytes: &[u8], offset: &mut usize) -> Result<u64, IrError> {
    let mut result: u64 = 0;
    let mut shift: u32 = 0;

    loop {
        if *offset >= bytes.len() {
            return Err(IrError::UnexpectedEof("truncated varint"));
        }
        let byte = bytes[*offset];
        *offset += 1;

        if shift == 63 && byte > 1 {
            return Err(IrError::VarintOverflow);
        }

        result |= ((byte & 0x7F) as u64) << shift;
        if byte & 0x80 == 0 {
            return Ok(result);
        }

        shift += 7;
        if shift > 63 {
            return Err(IrError::VarintOverflow);
        }
    }
}

/// Maps a signed `i64` to an unsigned `u64` via ZigZag encoding.
pub fn encode_zigzag(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

/// Recovers a signed `i64` from a ZigZag-encoded `u64`.
pub fn decode_zigzag(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

/// Deduplicated UTF-8 symbol table preserving insertion order.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SymbolTable {
    entries: Vec<String>,
    lookup: HashMap<String, usize>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn intern(&mut self, value: &str) -> usize {
        if let Some(&idx) = self.lookup.get(value) {
            return idx;
        }
        let idx = self.entries.len();
        let owned = value.to_owned();
        self.entries.push(owned.clone());
        self.lookup.insert(owned, idx);
        idx
    }

    pub fn get(&self, idx: usize) -> Option<&str> {
        self.entries.get(idx).map(|s| s.as_str())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }
}

struct IrEncoder {
    symbols: SymbolTable,
    var_slots: HashMap<String, usize>,
    next_slot: usize,
    code: Vec<u8>,
    strip_debug: bool,
}

impl IrEncoder {
    fn new(strip_debug: bool) -> Self {
        Self {
            symbols: SymbolTable::new(),
            var_slots: HashMap::new(),
            next_slot: 0,
            code: Vec::new(),
            strip_debug,
        }
    }

    fn slot_for(&mut self, name: &str) -> usize {
        if let Some(&slot) = self.var_slots.get(name) {
            return slot;
        }
        let slot = self.next_slot;
        self.next_slot += 1;
        self.var_slots.insert(name.to_owned(), slot);
        if !self.strip_debug {
            self.symbols.intern(name);
        }
        slot
    }

    fn encode_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::FnDecl { params, body, .. } => {
                for param in params {
                    self.slot_for(&param.name);
                }
                for inner in body {
                    self.encode_stmt(inner);
                }
            }
            Stmt::VarDecl { name, value, .. } => {
                self.encode_expr(value);
                let slot = self.slot_for(name);
                self.code.push(OP_STORE_VAR);
                encode_varint(slot as u64, &mut self.code);
            }
            Stmt::Return(expr_opt) => {
                if let Some(expr) = expr_opt {
                    self.encode_expr(expr);
                }
                self.code.push(OP_RET);
            }
            Stmt::Expr(expr) => self.encode_expr(expr),
            Stmt::TraitDecl { .. }
            | Stmt::ImplDecl { .. }
            | Stmt::StructDecl { .. }
            | Stmt::EnumDecl { .. } => {}
        }
    }

    fn encode_expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Located { expr, .. } => self.encode_expr(expr),
            Expr::Int(value) => {
                self.code.push(OP_CONST_INT);
                encode_varint(encode_zigzag(*value), &mut self.code);
            }
            Expr::Str(text) => {
                let idx = self.symbols.intern(text);
                self.code.push(OP_CONST_STR);
                encode_varint(idx as u64, &mut self.code);
            }
            Expr::Ident(name) => {
                let slot = self.slot_for(name);
                self.code.push(OP_LOAD_VAR);
                encode_varint(slot as u64, &mut self.code);
            }
            Expr::Call { callee, args } => {
                for arg in args {
                    self.encode_expr(arg);
                }
                let fn_idx = self.symbols.intern(callee);
                self.code.push(OP_CALL);
                encode_varint(fn_idx as u64, &mut self.code);
                encode_varint(args.len() as u64, &mut self.code);
            }
            Expr::Binary { left, op, right } => {
                self.encode_expr(left);
                self.encode_expr(right);
                let opcode = match op {
                    BinOp::Add => OP_ADD,
                    BinOp::Sub => OP_SUB,
                    BinOp::Mul => OP_MUL,
                    BinOp::Div => OP_DIV,
                };
                self.code.push(opcode);
            }
            Expr::Try(inner) => {
                self.encode_expr(inner);
                self.code.push(OP_TRY);
            }
        }
    }
}

/// Compiles a parsed Rorn AST into compact `.rir` binary bytes.
/// When `strip_debug` is true, header flag `1` is set and variable names are omitted from the symbol table.
pub fn compile_to_rir(program: &Program, strip_debug: bool) -> Vec<u8> {
    let mut encoder = IrEncoder::new(strip_debug);
    for stmt in &program.statements {
        encoder.encode_stmt(stmt);
    }
    for instance in crate::mono::monomorphize(program) {
        encoder.symbols.intern(&instance.mangled_name);
    }

    let flags = if strip_debug {
        FLAG_STRIPPED
    } else {
        FLAG_DEFAULT
    };

    let mut out = Vec::with_capacity(8 + encoder.code.len() + encoder.symbols.len() * 6);
    // 8-byte header: Magic "RORI", u16 version, u16 flags (little-endian).
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&IR_VERSION.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());

    // Compact deduplicated symbol table.
    encode_varint(encoder.symbols.len() as u64, &mut out);
    for entry in encoder.symbols.entries() {
        encode_varint(entry.len() as u64, &mut out);
        out.extend_from_slice(entry.as_bytes());
    }

    // Instruction stream.
    out.extend_from_slice(&encoder.code);
    out
}

/// Decodes the 8-byte header and symbol table, returning the remaining instruction stream slice.
pub fn decode_header_and_symbols(bytes: &[u8]) -> Result<(IrHeader, SymbolTable, &[u8]), IrError> {
    if bytes.len() < 8 {
        return Err(IrError::UnexpectedEof("header requires 8 bytes"));
    }
    if bytes[0..4] != MAGIC {
        return Err(IrError::InvalidMagic);
    }

    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != IR_VERSION {
        return Err(IrError::UnsupportedVersion(version));
    }
    let flags = u16::from_le_bytes([bytes[6], bytes[7]]);
    if flags != FLAG_DEFAULT && flags != FLAG_STRIPPED {
        return Err(IrError::UnsupportedFlags(flags));
    }

    let mut offset = 8;
    let count = decode_varint(bytes, &mut offset)?;
    let mut symbols = SymbolTable::new();

    for _ in 0..count {
        let len_u64 = decode_varint(bytes, &mut offset)?;
        let len = usize::try_from(len_u64).map_err(|_| IrError::VarintOverflow)?;
        let end = offset
            .checked_add(len)
            .ok_or(IrError::UnexpectedEof("symbol length overflow"))?;
        if end > bytes.len() {
            return Err(IrError::UnexpectedEof("truncated symbol entry"));
        }
        let s = std::str::from_utf8(&bytes[offset..end]).map_err(|_| IrError::InvalidUtf8)?;
        symbols.intern(s);
        offset = end;
    }

    Ok((IrHeader { version, flags }, symbols, &bytes[offset..]))
}
