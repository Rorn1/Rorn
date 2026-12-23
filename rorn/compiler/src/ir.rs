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
pub const OP_JUMP: u8 = 0x0C;
pub const OP_JUMP_IF_FALSE: u8 = 0x0D;
pub const OP_MATCH_TAG: u8 = 0x0E;
pub const OP_MAKE_CLOSURE: u8 = 0x0F;
pub const OP_RANGE: u8 = 0x10;
pub const OP_EQ: u8 = 0x11;
pub const OP_NE: u8 = 0x12;
pub const OP_LT: u8 = 0x13;
pub const OP_LE: u8 = 0x14;
pub const OP_GT: u8 = 0x15;
pub const OP_GE: u8 = 0x16;
pub const OP_AND: u8 = 0x17;
pub const OP_OR: u8 = 0x18;
pub const OP_CLOSURE_BODY: u8 = 0x19;
pub const OP_MAKE_TUPLE: u8 = 0x1A;
pub const OP_MATCH_TUPLE: u8 = 0x1B;
pub const OP_MATCH_FIELD: u8 = 0x1C;
pub const OP_DROP_VALUE: u8 = 0x1D;
pub const OP_ARENA_SCOPE: u8 = 0x1E;
pub const OP_ARENA_SCOPE_END: u8 = 0x1F;
const JUMP_OPERAND_BYTES: usize = 10;

struct ControlContext {
    label: Option<String>,
    continue_target: usize,
    break_jumps: Vec<usize>,
}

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

#[derive(Clone)]
struct ClosureBody {
    name: String,
    params: Vec<crate::ast::Param>,
    body: Expr,
    captures: Vec<(String, crate::closures::CaptureMode)>,
}

struct IrEncoder {
    symbols: SymbolTable,
    var_slots: HashMap<String, usize>,
    next_slot: usize,
    code: Vec<u8>,
    strip_debug: bool,
    control_stack: Vec<ControlContext>,
    closure_index: usize,
    closure_bodies: Vec<ClosureBody>,
    current_function: String,
}

impl IrEncoder {
    fn new(strip_debug: bool) -> Self {
        Self {
            symbols: SymbolTable::new(),
            var_slots: HashMap::new(),
            next_slot: 0,
            code: Vec::new(),
            strip_debug,
            control_stack: Vec::new(),
            closure_index: 0,
            closure_bodies: Vec::new(),
            current_function: String::new(),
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
            Stmt::FnDecl {
                name,
                params,
                body,
                ..
            } => {
                let previous_slots = std::mem::take(&mut self.var_slots);
                let previous_next_slot = std::mem::replace(&mut self.next_slot, 0);
                let previous_function =
                    std::mem::replace(&mut self.current_function, name.clone());
                let previous_closure_index = std::mem::replace(&mut self.closure_index, 0);
                for param in params {
                    self.slot_for(&param.name);
                }
                for inner in body {
                    self.encode_stmt(inner);
                }
                self.var_slots = previous_slots;
                self.next_slot = previous_next_slot;
                self.current_function = previous_function;
                self.closure_index = previous_closure_index;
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
            Stmt::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                self.encode_expr(condition);
                let false_jump = self.emit_jump(OP_JUMP_IF_FALSE);
                for stmt in then_body {
                    self.encode_stmt(stmt);
                }
                if else_body.is_empty() {
                    let end = self.code.len();
                    self.patch_jump(false_jump, end);
                } else {
                    let end_jump = self.emit_jump(OP_JUMP);
                    let else_start = self.code.len();
                    self.patch_jump(false_jump, else_start);
                    for stmt in else_body {
                        self.encode_stmt(stmt);
                    }
                    let end = self.code.len();
                    self.patch_jump(end_jump, end);
                }
            }
            Stmt::IfLet {
                pattern,
                value,
                then_body,
                else_body,
                ..
            } => {
                self.encode_expr(value);
                self.encode_pattern_test(pattern);
                let false_jump = self.emit_jump(OP_JUMP_IF_FALSE);
                for stmt in then_body {
                    self.encode_stmt(stmt);
                }
                if else_body.is_empty() {
                    let end = self.code.len();
                    self.patch_jump(false_jump, end);
                } else {
                    let end_jump = self.emit_jump(OP_JUMP);
                    let else_start = self.code.len();
                    self.patch_jump(false_jump, else_start);
                    for stmt in else_body {
                        self.encode_stmt(stmt);
                    }
                    let end = self.code.len();
                    self.patch_jump(end_jump, end);
                }
            }
            Stmt::While {
                label,
                condition,
                body,
                ..
            } => {
                let start = self.code.len();
                self.encode_expr(condition);
                let exit_jump = self.emit_jump(OP_JUMP_IF_FALSE);
                self.control_stack.push(ControlContext {
                    label: label.clone(),
                    continue_target: start,
                    break_jumps: Vec::new(),
                });
                for stmt in body {
                    self.encode_stmt(stmt);
                }
                let context = self.control_stack.pop().unwrap();
                let back = self.emit_jump(OP_JUMP);
                self.patch_jump(back, start);
                let end = self.code.len();
                self.patch_jump(exit_jump, end);
                self.patch_breaks(context.break_jumps, end);
            }
            Stmt::Loop { label, body, .. } => {
                let start = self.code.len();
                self.control_stack.push(ControlContext {
                    label: label.clone(),
                    continue_target: start,
                    break_jumps: Vec::new(),
                });
                for stmt in body {
                    self.encode_stmt(stmt);
                }
                let context = self.control_stack.pop().unwrap();
                let back = self.emit_jump(OP_JUMP);
                self.patch_jump(back, start);
                let end = self.code.len();
                self.patch_breaks(context.break_jumps, end);
            }
            Stmt::For {
                label,
                binding,
                iterator,
                body,
                ..
            } => {
                if let Expr::Range { start, end, inclusive } = unlocated_expr(iterator) {
                    self.encode_expr(&start);
                    self.encode_expr(&end);
                    self.code.push(OP_RANGE);
                    encode_varint(u64::from(*inclusive), &mut self.code);
                    let slot = self.slot_for(binding);
                    encode_varint(slot as u64, &mut self.code);
                    let loop_start = self.code.len();
                    let exit_jump = self.emit_jump(OP_JUMP_IF_FALSE);
                    self.control_stack.push(ControlContext {
                        label: label.clone(),
                        continue_target: loop_start,
                        break_jumps: Vec::new(),
                    });
                    for stmt in body {
                        self.encode_stmt(stmt);
                    }
                    let context = self.control_stack.pop().unwrap();
                    self.code.push(OP_RANGE);
                    encode_varint(slot as u64, &mut self.code);
                    let back = self.emit_jump(OP_JUMP);
                    self.patch_jump(back, loop_start);
                    let end_offset = self.code.len();
                    self.patch_jump(exit_jump, end_offset);
                    self.patch_breaks(context.break_jumps, end_offset);
                }
            }
            Stmt::Break { label, value, .. } => {
                if let Some(value) = value {
                    self.encode_expr(value);
                }
                if let Some(index) = self.control_target(label.as_deref()) {
                    let jump = self.emit_jump(OP_JUMP);
                    self.control_stack[index].break_jumps.push(jump);
                }
            }
            Stmt::Continue { label, .. } => {
                if let Some(index) = self.control_target(label.as_deref()) {
                    let target = self.control_stack[index].continue_target;
                    let jump = self.emit_jump(OP_JUMP);
                    self.patch_jump(jump, target);
                }
            }
            Stmt::Block { label, body, .. } => {
                let start = self.code.len();
                self.control_stack.push(ControlContext {
                    label: label.clone(),
                    continue_target: start,
                    break_jumps: Vec::new(),
                });
                for stmt in body {
                    self.encode_stmt(stmt);
                }
                let context = self.control_stack.pop().unwrap();
                let end = self.code.len();
                self.patch_breaks(context.break_jumps, end);
            }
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
                if callee == "drop" && args.len() == 1 {
                    self.encode_expr(&args[0]);
                    self.code.push(OP_DROP_VALUE);
                    return;
                }
                if callee == "arena_scope" && args.len() == 1 {
                    self.code.push(OP_ARENA_SCOPE);
                    self.encode_expr(&args[0]);
                    self.code.push(OP_ARENA_SCOPE_END);
                    return;
                }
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
                    BinOp::Eq => OP_EQ,
                    BinOp::NotEq => OP_NE,
                    BinOp::Less => OP_LT,
                    BinOp::LessEq => OP_LE,
                    BinOp::Greater => OP_GT,
                    BinOp::GreaterEq => OP_GE,
                    BinOp::And => OP_AND,
                    BinOp::Or => OP_OR,
                };
                self.code.push(opcode);
            }
            Expr::Range { start, end, inclusive } => {
                self.encode_expr(start);
                self.encode_expr(end);
                self.code.push(OP_RANGE);
                encode_varint(u64::from(*inclusive), &mut self.code);
            }
            Expr::Tuple(items) => {
                for item in items {
                    self.encode_expr(item);
                }
                self.code.push(OP_MAKE_TUPLE);
                encode_varint(items.len() as u64, &mut self.code);
            }
            Expr::Match { scrutinee, arms } => {
                self.encode_expr(scrutinee);
                let mut pending_ends = Vec::new();
                for arm in arms {
                    self.encode_pattern_test(&arm.pattern);
                    if let Some(guard) = &arm.guard {
                        self.encode_expr(guard);
                        self.code.push(OP_AND);
                    }
                    let next_arm = self.emit_jump(OP_JUMP_IF_FALSE);
                    self.encode_expr(&arm.body);
                    pending_ends.push(self.emit_jump(OP_JUMP));
                    let next = self.code.len();
                    self.patch_jump(next_arm, next);
                }
                let end = self.code.len();
                for jump in pending_ends {
                    self.patch_jump(jump, end);
                }
            }
            Expr::Closure {
                params,
                body,
                move_capture,
            } => {
                let visible = self
                    .var_slots
                    .keys()
                    .enumerate()
                    .map(|(index, name)| (name.clone(), crate::types::TyId(index as u32)))
                    .collect::<HashMap<_, _>>();
                let mode = if *move_capture {
                    crate::closures::CaptureMode::Move
                } else {
                    crate::closures::CaptureMode::ByReference
                };
                let info = crate::closures::analyze_closure_with_mode(
                    &self.current_function,
                    self.closure_index,
                    params,
                    body,
                    &visible,
                    mode,
                );
                self.closure_index += 1;
                let fn_idx = self.symbols.intern(&info.lifted_function_name);
                self.code.push(OP_MAKE_CLOSURE);
                encode_varint(fn_idx as u64, &mut self.code);
                encode_varint(params.len() as u64, &mut self.code);
                encode_varint(info.captures.len() as u64, &mut self.code);
                let captures = info
                    .captures
                    .into_iter()
                    .map(|capture| (capture.name, capture.mode))
                    .collect::<Vec<_>>();
                for (capture, mode) in &captures {
                    let slot = self.slot_for(capture);
                    encode_varint(slot as u64, &mut self.code);
                    encode_varint(capture_mode_code(*mode), &mut self.code);
                }
                self.closure_bodies.push(ClosureBody {
                    name: info.lifted_function_name,
                    params: params.clone(),
                    body: (**body).clone(),
                    captures,
                });
            }
            Expr::Try(inner) => {
                self.encode_expr(inner);
                self.code.push(OP_TRY);
            }
        }
    }

    fn emit_jump(&mut self, opcode: u8) -> usize {
        self.code.push(opcode);
        let operand = self.code.len();
        self.code.resize(operand + JUMP_OPERAND_BYTES, 0x80);
        self.code[operand + JUMP_OPERAND_BYTES - 1] = 0;
        operand
    }

    fn patch_jump(&mut self, operand: usize, target: usize) {
        let mut value = target as u64;
        for index in 0..JUMP_OPERAND_BYTES {
            let byte = (value & 0x7f) as u8;
            value >>= 7;
            self.code[operand + index] = if index + 1 == JUMP_OPERAND_BYTES {
                byte
            } else {
                byte | 0x80
            };
        }
    }

    fn patch_breaks(&mut self, jumps: Vec<usize>, target: usize) {
        for jump in jumps {
            self.patch_jump(jump, target);
        }
    }

    fn control_target(&self, label: Option<&str>) -> Option<usize> {
        self.control_stack.iter().rposition(|context| match label {
            Some(label) => context.label.as_deref() == Some(label),
            None => true,
        })
    }

    fn encode_pattern_test(&mut self, pattern: &crate::ast::Pattern) {
        use crate::ast::Pattern;
        match pattern {
            Pattern::Variant { name, .. } => {
                let symbol = self.symbols.intern(name);
                self.code.push(OP_MATCH_TAG);
                encode_varint(symbol as u64, &mut self.code);
            }
            Pattern::Or(patterns) => {
                for (index, alternative) in patterns.iter().enumerate() {
                    self.encode_pattern_test(alternative);
                    if index > 0 {
                        self.code.push(OP_OR);
                    }
                }
            }
            Pattern::Int(value) => {
                self.code.push(OP_CONST_INT);
                encode_varint(encode_zigzag(*value), &mut self.code);
                self.code.push(OP_EQ);
            }
            Pattern::Str(value) => {
                let symbol = self.symbols.intern(value);
                self.code.push(OP_CONST_STR);
                encode_varint(symbol as u64, &mut self.code);
                self.code.push(OP_EQ);
            }
            Pattern::Bool(value) => {
                self.code.push(OP_CONST_INT);
                encode_varint(encode_zigzag(i64::from(*value)), &mut self.code);
                self.code.push(OP_EQ);
            }
            Pattern::Range {
                start,
                end,
                inclusive,
            } => {
                self.code.push(OP_CONST_INT);
                encode_varint(encode_zigzag(*start), &mut self.code);
                self.code.push(OP_GE);
                self.code.push(OP_CONST_INT);
                encode_varint(encode_zigzag(*end), &mut self.code);
                self.code.push(if *inclusive { OP_LE } else { OP_LT });
                self.code.push(OP_AND);
            }
            Pattern::Tuple(items) => {
                self.code.push(OP_MATCH_TUPLE);
                encode_varint(items.len() as u64, &mut self.code);
                for item in items {
                    self.encode_pattern_test(item);
                }
            }
            Pattern::Struct { fields, .. } => {
                for (name, pattern) in fields {
                    let symbol = self.symbols.intern(name);
                    self.code.push(OP_MATCH_FIELD);
                    encode_varint(symbol as u64, &mut self.code);
                    self.encode_pattern_test(pattern);
                }
            }
            Pattern::Wildcard | Pattern::Binding(_) => {
                self.code.push(OP_CONST_INT);
                encode_varint(encode_zigzag(1), &mut self.code);
            }
        }
    }

    fn encode_closure_bodies(&mut self) {
        let mut index = 0;
        while index < self.closure_bodies.len() {
            let closure = self.closure_bodies[index].clone();
            index += 1;
            let previous_slots = std::mem::take(&mut self.var_slots);
            let previous_next_slot = std::mem::replace(&mut self.next_slot, 0);
            let previous_function =
                std::mem::replace(&mut self.current_function, closure.name.clone());
            for (capture, _) in &closure.captures {
                self.slot_for(capture);
            }
            for param in &closure.params {
                self.slot_for(&param.name);
            }
            let symbol = self.symbols.intern(&closure.name);
            self.code.push(OP_CLOSURE_BODY);
            encode_varint(symbol as u64, &mut self.code);
            encode_varint(closure.params.len() as u64, &mut self.code);
            encode_varint(closure.captures.len() as u64, &mut self.code);
            for (_, mode) in &closure.captures {
                encode_varint(capture_mode_code(*mode), &mut self.code);
            }
            self.encode_expr(&closure.body);
            self.code.push(OP_RET);
            self.var_slots = previous_slots;
            self.next_slot = previous_next_slot;
            self.current_function = previous_function;
        }
    }
}

fn unlocated_expr(expr: &Expr) -> &Expr {
    match expr {
        Expr::Located { expr, .. } => unlocated_expr(expr),
        other => other,
    }
}

fn capture_mode_code(mode: crate::closures::CaptureMode) -> u64 {
    match mode {
        crate::closures::CaptureMode::ByValue => 0,
        crate::closures::CaptureMode::ByReference => 1,
        crate::closures::CaptureMode::Move => 2,
    }
}

/// Compiles a parsed Rorn AST into compact `.rir` binary bytes.
/// When `strip_debug` is true, header flag `1` is set and variable names are omitted from the symbol table.
pub fn compile_to_rir(program: &Program, strip_debug: bool) -> Vec<u8> {
    let mut encoder = IrEncoder::new(strip_debug);
    for stmt in &program.statements {
        encoder.encode_stmt(stmt);
    }
    encoder.encode_closure_bodies();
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
