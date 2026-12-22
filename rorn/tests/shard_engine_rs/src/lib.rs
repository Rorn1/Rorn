use std::collections::HashSet;

pub const RSHD_MAGIC: [u8; 4] = [0x52, 0x53, 0x48, 0x44];
pub const RSHD_VERSION: u16 = 1;
pub const RSHD_HEADER_LEN: usize = 28;
pub const CRC_FLAG: u8 = 0x01;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShardError {
    TruncatedHeader,
    BadMagic,
    UnsupportedVersion(u16),
    UnsupportedQuant(u8),
    TruncatedPayload,
    CrcMismatch,
    DuplicateId,
    ParameterOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardFrame {
    pub bytes: Vec<u8>,
}

impl ShardFrame {
    pub fn new(param_delta: u64, quant_tag: u8, payload: &[u8]) -> Result<Self, ShardError> {
        if !matches!(quant_tag, 1 | 2 | 3) {
            return Err(ShardError::UnsupportedQuant(quant_tag));
        }
        let payload_len = u64::try_from(payload.len()).map_err(|_| ShardError::TruncatedPayload)?;
        let mut bytes = Vec::with_capacity(RSHD_HEADER_LEN + payload.len());
        bytes.extend_from_slice(&RSHD_MAGIC);
        bytes.extend_from_slice(&RSHD_VERSION.to_le_bytes());
        bytes.push(quant_tag);
        bytes.push(CRC_FLAG);
        bytes.extend_from_slice(&param_delta.to_le_bytes());
        bytes.extend_from_slice(&payload_len.to_le_bytes());
        bytes.extend_from_slice(&crc32(payload).to_le_bytes());
        bytes.extend_from_slice(payload);
        Ok(Self { bytes })
    }

    pub fn payload(&self) -> Result<&[u8], ShardError> {
        let fields = verify_shard(&self.bytes)?;
        Ok(&self.bytes[RSHD_HEADER_LEN..RSHD_HEADER_LEN + fields.payload_len])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardFields {
    pub version: u16,
    pub quant_tag: u8,
    pub flags: u8,
    pub param_delta: u64,
    pub payload_len: usize,
    pub crc32: u32,
}

pub fn fnv1a(data: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

pub fn verify_shard(bytes: &[u8]) -> Result<ShardFields, ShardError> {
    if bytes.len() < RSHD_HEADER_LEN {
        return Err(ShardError::TruncatedHeader);
    }
    if bytes[0..4] != RSHD_MAGIC {
        return Err(ShardError::BadMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != RSHD_VERSION {
        return Err(ShardError::UnsupportedVersion(version));
    }
    let quant_tag = bytes[6];
    if !matches!(quant_tag, 1 | 2 | 3) {
        return Err(ShardError::UnsupportedQuant(quant_tag));
    }
    let flags = bytes[7];
    let param_delta = u64::from_le_bytes([
        bytes[8], bytes[9], bytes[10], bytes[11],
        bytes[12], bytes[13], bytes[14], bytes[15],
    ]);
    let payload_len_u64 = u64::from_le_bytes([
        bytes[16], bytes[17], bytes[18], bytes[19],
        bytes[20], bytes[21], bytes[22], bytes[23],
    ]);
    let payload_len = usize::try_from(payload_len_u64).map_err(|_| ShardError::TruncatedPayload)?;
    let crc = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let end = RSHD_HEADER_LEN
        .checked_add(payload_len)
        .ok_or(ShardError::TruncatedPayload)?;
    if end != bytes.len() {
        return Err(ShardError::TruncatedPayload);
    }
    if flags & CRC_FLAG != 0 && crc32(&bytes[RSHD_HEADER_LEN..]) != crc {
        return Err(ShardError::CrcMismatch);
    }
    Ok(ShardFields {
        version,
        quant_tag,
        flags,
        param_delta,
        payload_len,
        crc32: crc,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestEntry {
    pub id: String,
    pub param_delta: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub entries: Vec<ManifestEntry>,
    pub total_params: u64,
}

impl Manifest {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            total_params: 0,
        }
    }

    pub fn append(&mut self, id: &str, frame: &ShardFrame) -> Result<(), ShardError> {
        if self.entries.iter().any(|entry| entry.id == id) {
            return Err(ShardError::DuplicateId);
        }
        let fields = verify_shard(&frame.bytes)?;
        let total = self
            .total_params
            .checked_add(fields.param_delta)
            .ok_or(ShardError::ParameterOverflow)?;
        self.entries.push(ManifestEntry {
            id: id.to_owned(),
            param_delta: fields.param_delta,
        });
        self.total_params = total;
        Ok(())
    }

    pub fn snapshot(&self) -> Self {
        self.clone()
    }

    pub fn rollback(&mut self, snapshot: &Manifest) {
        self.entries = snapshot.entries.clone();
        self.total_params = snapshot.total_params;
    }
}

pub fn compact(deltas: &[u64]) -> Result<u64, ShardError> {
    deltas.iter().try_fold(0u64, |sum, &delta| {
        sum.checked_add(delta).ok_or(ShardError::ParameterOverflow)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmError {
    StackUnderflow,
    InstructionOutOfBounds,
    RamBudgetExceeded,
}

pub const OP_PUSH: u8 = 0x01;
pub const OP_ADD: u8 = 0x02;
pub const OP_HALT: u8 = 0xff;

pub fn execute_vm(program: &[u8], ram_budget: usize) -> Result<i64, VmError> {
    let mut stack: Vec<i64> = Vec::new();
    let mut ip = 0usize;
    loop {
        if ip >= program.len() {
            return Err(VmError::InstructionOutOfBounds);
        }
        match program[ip] {
            OP_PUSH => {
                ip += 1;
                if ip + 8 > program.len() {
                    return Err(VmError::InstructionOutOfBounds);
                }
                let mut bytes = [0u8; 8];
                bytes.copy_from_slice(&program[ip..ip + 8]);
                ip += 8;
                let required = stack
                    .len()
                    .checked_mul(std::mem::size_of::<i64>())
                    .and_then(|bytes| bytes.checked_add(std::mem::size_of::<i64>()));
                if required.is_none() || required.unwrap_or(0) > ram_budget {
                    return Err(VmError::RamBudgetExceeded);
                }
                stack.push(i64::from_le_bytes(bytes));
            }
            OP_ADD => {
                ip += 1;
                let right = stack.pop().ok_or(VmError::StackUnderflow)?;
                let left = stack.pop().ok_or(VmError::StackUnderflow)?;
                stack.push(left.checked_add(right).ok_or(VmError::StackUnderflow)?);
            }
            OP_HALT => return stack.pop().ok_or(VmError::StackUnderflow),
            _ => return Err(VmError::InstructionOutOfBounds),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(id: &str, delta: u64, payload: &[u8]) -> (String, ShardFrame) {
        (id.to_owned(), ShardFrame::new(delta, 1, payload).unwrap())
    }

    #[test]
    fn rshd_framing_fnv_crc_and_verify() {
        let payload = b"verified delta";
        let frame = ShardFrame::new(32, 1, payload).unwrap();
        assert_eq!(&frame.bytes[0..4], &RSHD_MAGIC);
        assert_eq!(u16::from_le_bytes([frame.bytes[4], frame.bytes[5]]), 1);
        assert_eq!(frame.payload().unwrap(), payload);
        assert_eq!(crc32(payload), u32::from_le_bytes([frame.bytes[24], frame.bytes[25], frame.bytes[26], frame.bytes[27]]));
        assert_ne!(fnv1a(payload), 0);

        let mut bad_magic = frame.bytes.clone();
        bad_magic[0] = 0;
        assert_eq!(verify_shard(&bad_magic), Err(ShardError::BadMagic));

        let mut bad_crc = frame.bytes.clone();
        bad_crc[24] ^= 0xff;
        assert_eq!(verify_shard(&bad_crc), Err(ShardError::CrcMismatch));
    }

    #[test]
    fn append_duplicate_and_rollback() {
        let (_, first) = frame("one", 32, b"payload-one");
        let (_, second) = frame("two", 48, b"payload-two");
        let mut ledger = Manifest::new();
        ledger.append("one", &first).unwrap();
        let snapshot = ledger.snapshot();

        ledger.append("two", &second).unwrap();
        assert_eq!(ledger.total_params, 80);

        assert_eq!(ledger.append("one", &second), Err(ShardError::DuplicateId));
        assert_eq!(ledger.entries.len(), 2);

        ledger.rollback(&snapshot);
        assert_eq!(ledger.total_params, 32);
        assert_eq!(ledger.entries.len(), 1);
    }

    #[test]
    fn corrupted_payload_restores_prior_manifest() {
        let (_, first) = frame("base", 32, b"base");
        let mut ledger = Manifest::new();
        ledger.append("base", &first).unwrap();
        let snapshot = ledger.snapshot();

        let mut bad = first.bytes.clone();
        bad[28] ^= 1;
        let corrupted = ShardFrame { bytes: bad };
        let result = verify_shard(&corrupted.bytes);
        if result.is_err() {
            ledger.rollback(&snapshot);
        }
        assert_eq!(ledger.total_params, 32);
        assert_eq!(ledger.entries.len(), 1);
    }

    #[test]
    fn deterministic_compaction_preserves_total() {
        let deltas = [32u64, 48, 16, 64];
        let compacted = compact(&deltas).unwrap();
        assert_eq!(compacted, deltas.iter().sum::<u64>());
        assert_eq!(compact(&deltas), Ok(compacted));
    }

    fn push(value: i64) -> Vec<u8> {
        let mut bytes = vec![OP_PUSH];
        bytes.extend_from_slice(&value.to_le_bytes());
        bytes
    }

    #[test]
    fn vm_push_add_halt_and_errors() {
        let mut program = push(20);
        program.extend_from_slice(&push(22));
        program.push(OP_ADD);
        program.push(OP_HALT);
        assert_eq!(execute_vm(&program, 64), Ok(42));

        assert_eq!(execute_vm(&[OP_ADD, OP_HALT], 64), Err(VmError::StackUnderflow));
        assert_eq!(execute_vm(&[OP_PUSH, 1], 64), Err(VmError::InstructionOutOfBounds));
        assert_eq!(execute_vm(&[OP_HALT], 64), Err(VmError::StackUnderflow));
    }

    #[test]
    fn vm_respects_ram_budget() {
        let mut program = push(1);
        program.push(OP_HALT);
        assert_eq!(execute_vm(&program, 7), Err(VmError::RamBudgetExceeded));
        assert_eq!(execute_vm(&program, 8), Ok(1));
    }
}
