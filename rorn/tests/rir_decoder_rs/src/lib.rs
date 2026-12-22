use std::collections::HashMap;
use std::convert::TryFrom;

pub const RORI_MAGIC: [u8; 4] = [0x52, 0x4F, 0x52, 0x49];
pub const IR_VERSION: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    TruncatedHeader,
    WrongMagic,
    UnsupportedVersion(u16),
    UnsupportedFlags(u16),
    TruncatedVarint,
    VarintOverflow,
    TruncatedSymbolTable,
    InvalidSymbolIndex { index: u64, count: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub version: u16,
    pub flags: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolTable {
    entries: Vec<String>,
    lookup: HashMap<String, usize>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            lookup: HashMap::new(),
        }
    }

    pub fn intern(&mut self, value: &str) -> usize {
        if let Some(&index) = self.lookup.get(value) {
            return index;
        }
        let index = self.entries.len();
        self.entries.push(value.to_owned());
        self.lookup.insert(value.to_owned(), index);
        index
    }

    pub fn get(&self, index: u64) -> Result<&str, DecodeError> {
        let index = usize::try_from(index).map_err(|_| DecodeError::InvalidSymbolIndex {
            index,
            count: self.entries.len(),
        })?;
        self.entries
            .get(index)
            .map(String::as_str)
            .ok_or(DecodeError::InvalidSymbolIndex {
                index: index as u64,
                count: self.entries.len(),
            })
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }
}

pub fn decode_varint(bytes: &[u8], offset: &mut usize) -> Result<u64, DecodeError> {
    let mut value = 0u64;
    let mut shift = 0u32;
    loop {
        if *offset >= bytes.len() {
            return Err(DecodeError::TruncatedVarint);
        }
        let byte = bytes[*offset];
        *offset += 1;

        if shift == 63 && byte & 0x7f > 1 {
            return Err(DecodeError::VarintOverflow);
        }

        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }

        if shift >= 63 {
            return Err(DecodeError::VarintOverflow);
        }
        shift += 7;
    }
}

pub fn encode_varint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            return;
        }
    }
}

pub fn decode_header_and_symbols(bytes: &[u8]) -> Result<(Header, SymbolTable, &[u8]), DecodeError> {
    if bytes.len() < 8 {
        return Err(DecodeError::TruncatedHeader);
    }
    if bytes[0..4] != RORI_MAGIC {
        return Err(DecodeError::WrongMagic);
    }

    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != IR_VERSION {
        return Err(DecodeError::UnsupportedVersion(version));
    }
    let flags = u16::from_le_bytes([bytes[6], bytes[7]]);
    if flags > 1 {
        return Err(DecodeError::UnsupportedFlags(flags));
    }

    let mut offset = 8;
    let count = decode_varint(bytes, &mut offset)?;
    let mut symbols = SymbolTable::new();
    for _ in 0..count {
        let len = decode_varint(bytes, &mut offset)?;
        let len = usize::try_from(len).map_err(|_| DecodeError::TruncatedSymbolTable)?;
        let end = offset
            .checked_add(len)
            .ok_or(DecodeError::TruncatedSymbolTable)?;
        if end > bytes.len() {
            return Err(DecodeError::TruncatedSymbolTable);
        }
        let text = std::str::from_utf8(&bytes[offset..end])
            .map_err(|_| DecodeError::TruncatedSymbolTable)?;
        symbols.intern(text);
        offset = end;
    }
    Ok((Header { version, flags }, symbols, &bytes[offset..]))
}

pub fn encode_sample_rir(symbols: &[&str], code: &[u8]) -> Vec<u8> {
    let mut table = SymbolTable::new();
    let mut out = Vec::new();
    out.extend_from_slice(&RORI_MAGIC);
    out.extend_from_slice(&IR_VERSION.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    for symbol in symbols {
        table.intern(symbol);
    }
    encode_varint(table.entries().len() as u64, &mut out);
    for entry in table.entries() {
        encode_varint(entry.len() as u64, &mut out);
        out.extend_from_slice(entry.as_bytes());
    }
    out.extend_from_slice(code);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rir() -> Vec<u8> {
        encode_sample_rir(&["print", "Hello", "print"], &[0x07, 0x00, 0x01, 0x08])
    }

    #[test]
    fn valid_header_and_symbol_table_decode() {
        let bytes = sample_rir();
        let (header, symbols, code) =
            decode_header_and_symbols(&bytes).expect("valid sample must decode");
        assert_eq!(header.version, 1);
        assert_eq!(header.flags, 0);
        assert_eq!(symbols.entries(), &["print".to_owned(), "Hello".to_owned()]);
        assert_eq!(code, &[0x07, 0x00, 0x01, 0x08]);
    }

    #[test]
    fn rejects_truncated_wrong_magic_and_unsupported_headers() {
        assert_eq!(
            decode_header_and_symbols(&[0x52, 0x4f, 0x52]),
            Err(DecodeError::TruncatedHeader)
        );

        let mut wrong = sample_rir();
        wrong[0] = 0x42;
        assert_eq!(
            decode_header_and_symbols(&wrong),
            Err(DecodeError::WrongMagic)
        );

        let mut version = sample_rir();
        version[4..6].copy_from_slice(&2u16.to_le_bytes());
        assert_eq!(
            decode_header_and_symbols(&version),
            Err(DecodeError::UnsupportedVersion(2))
        );

        let mut flags = sample_rir();
        flags[6..8].copy_from_slice(&2u16.to_le_bytes());
        assert_eq!(
            decode_header_and_symbols(&flags),
            Err(DecodeError::UnsupportedFlags(2))
        );
    }

    #[test]
    fn leb128_round_trip_truncated_and_overflow() {
        for value in [0u64, 1, 127, 128, 300, u64::MAX] {
            let mut encoded = Vec::new();
            encode_varint(value, &mut encoded);
            let mut offset = 0;
            assert_eq!(decode_varint(&encoded, &mut offset), Ok(value));
            assert_eq!(offset, encoded.len());
        }

        assert_eq!(
            decode_varint(&[0x80, 0x80], &mut 0usize),
            Err(DecodeError::TruncatedVarint)
        );

        let overflow = [0x80u8; 10];
        assert_eq!(
            decode_varint(&overflow, &mut 0usize),
            Err(DecodeError::VarintOverflow)
        );
    }

    #[test]
    fn symbol_deduplication_and_index_bounds() {
        let mut table = SymbolTable::new();
        assert_eq!(table.intern("print"), 0);
        assert_eq!(table.intern("Hello"), 1);
        assert_eq!(table.intern("print"), 0);
        assert_eq!(table.entries(), &["print".to_owned(), "Hello".to_owned()]);
        assert!(matches!(
            table.get(2),
            Err(DecodeError::InvalidSymbolIndex { .. })
        ));
    }

    #[test]
    fn deterministic_reencoding_is_byte_identical() {
        let first = encode_sample_rir(&["print", "Hello", "print"], &[0x07, 0x00, 0x01, 0x08]);
        let second = encode_sample_rir(&["print", "Hello", "print"], &[0x07, 0x00, 0x01, 0x08]);
        assert_eq!(first, second);
        assert_eq!(&first[0..4], &RORI_MAGIC);
    }
}
