use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

/// Allowed quantization labels matching `ai/spec/shard_protocol.md`.
pub fn is_valid_quant(quant: &str) -> bool {
    matches!(quant, "f32" | "q8_0" | "q4_0")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardEntry {
    pub id: String,
    pub file: String,
    pub param_delta: u64,
    pub quant: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrowableManifest {
    pub model_name: String,
    pub total_params: u64,
    pub shards: Vec<ShardEntry>,
}

impl GrowableManifest {
    pub fn new(model_name: impl Into<String>) -> Self {
        Self {
            model_name: model_name.into(),
            total_params: 0,
            shards: Vec::new(),
        }
    }

    /// Appends a new shard entry and increments `total_params` without mutating existing shards.
    pub fn append_shard(&mut self, entry: ShardEntry) -> Result<(), &'static str> {
        if entry.id.is_empty() || entry.file.is_empty() {
            return Err("shard id and file name must be non-empty");
        }
        if !is_valid_quant(&entry.quant) {
            return Err("unsupported quantization tag (expected f32, q8_0, or q4_0)");
        }
        if self.shards.iter().any(|s| s.id == entry.id) {
            return Err("duplicate shard id in manifest");
        }
        let next_total = self
            .total_params
            .checked_add(entry.param_delta)
            .ok_or("total_params overflow")?;
        self.total_params = next_total;
        self.shards.push(entry);
        Ok(())
    }

    /// Deterministic JSON serializer with zero external crate dependencies.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\n");
        out.push_str("  \"model_name\": ");
        push_json_string(&mut out, &self.model_name);
        out.push_str(",\n");
        out.push_str(&format!("  \"total_params\": {},\n", self.total_params));
        out.push_str("  \"shards\": [");

        if !self.shards.is_empty() {
            out.push('\n');
            for (idx, shard) in self.shards.iter().enumerate() {
                out.push_str("    {\n");
                out.push_str("      \"id\": ");
                push_json_string(&mut out, &shard.id);
                out.push_str(",\n      \"file\": ");
                push_json_string(&mut out, &shard.file);
                out.push_str(&format!(",\n      \"param_delta\": {},\n", shard.param_delta));
                out.push_str("      \"quant\": ");
                push_json_string(&mut out, &shard.quant);
                out.push_str(&format!(",\n      \"bytes\": {}\n", shard.bytes));
                out.push_str("    }");
                if idx + 1 < self.shards.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str("  ");
        }

        out.push_str("]\n}\n");
        out
    }

    /// Zero-dependency JSON deserializer validating required fields and cumulative param totals.
    pub fn from_json(input: &str) -> Result<Self, String> {
        let mut parser = JsonParser::new(input);
        parser.skip_ws();
        parser.expect_byte(b'{')?;

        let mut model_name: Option<String> = None;
        let mut total_params: Option<u64> = None;
        let mut shards: Option<Vec<ShardEntry>> = None;

        parser.skip_ws();
        if parser.peek_byte() != Some(b'}') {
            loop {
                parser.skip_ws();
                let key = parser.parse_string()?;
                parser.skip_ws();
                parser.expect_byte(b':')?;
                parser.skip_ws();

                match key.as_str() {
                    "model_name" => model_name = Some(parser.parse_string()?),
                    "total_params" => total_params = Some(parser.parse_u64()?),
                    "shards" => shards = Some(parser.parse_shard_array()?),
                    other => return Err(format!("unexpected manifest field '{}'", other)),
                }

                parser.skip_ws();
                match parser.peek_byte() {
                    Some(b',') => {
                        parser.pos += 1;
                    }
                    Some(b'}') => break,
                    _ => return Err("expected ',' or '}' in manifest object".to_string()),
                }
            }
        }

        parser.expect_byte(b'}')?;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return Err("trailing characters after manifest JSON".to_string());
        }

        let model_name = model_name.ok_or_else(|| "missing field 'model_name'".to_string())?;
        let declared_total =
            total_params.ok_or_else(|| "missing field 'total_params'".to_string())?;
        let shard_list = shards.ok_or_else(|| "missing field 'shards'".to_string())?;

        let mut manifest = GrowableManifest::new(model_name);
        for entry in shard_list {
            manifest
                .append_shard(entry)
                .map_err(|e| e.to_string())?;
        }
        if manifest.total_params != declared_total {
            return Err(format!(
                "total_params mismatch: declared {}, sum of shards {}",
                declared_total, manifest.total_params
            ));
        }
        Ok(manifest)
    }

    /// Atomically persists `manifest.json` using write-temp + sync + rename.
    pub fn write_atomic(&self, path: &Path) -> Result<(), String> {
        let json = self.to_json();
        let tmp_name = format!(
            "{}.tmp",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("manifest.json")
        );
        let tmp_path = path.with_file_name(tmp_name);

        {
            let mut file = File::create(&tmp_path)
                .map_err(|e| format!("failed to create '{}': {}", tmp_path.display(), e))?;
            file.write_all(json.as_bytes())
                .map_err(|e| format!("failed to write '{}': {}", tmp_path.display(), e))?;
            file.sync_all()
                .map_err(|e| format!("failed to sync '{}': {}", tmp_path.display(), e))?;
        }

        fs::rename(&tmp_path, path)
            .map_err(|e| format!("failed to rename manifest into '{}': {}", path.display(), e))
    }
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn peek_byte(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek_byte() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), String> {
        match self.peek_byte() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            other => Err(format!(
                "expected '{}', found {:?}",
                expected as char,
                other.map(|c| c as char)
            )),
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect_byte(b'"')?;
        let mut raw = Vec::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            self.pos += 1;
            match b {
                b'"' => {
                    return String::from_utf8(raw)
                        .map_err(|_| "invalid UTF-8 in JSON string".to_string());
                }
                b'\\' => {
                    let esc = self
                        .bytes
                        .get(self.pos)
                        .copied()
                        .ok_or_else(|| "unterminated escape sequence in JSON string".to_string())?;
                    self.pos += 1;
                    match esc {
                        b'"' => raw.push(b'"'),
                        b'\\' => raw.push(b'\\'),
                        b'n' => raw.push(b'\n'),
                        b'r' => raw.push(b'\r'),
                        b't' => raw.push(b'\t'),
                        other => {
                            return Err(format!("unsupported JSON escape '\\{}'", other as char));
                        }
                    }
                }
                other => raw.push(other),
            }
        }
        Err("unterminated JSON string".to_string())
    }

    fn parse_u64(&mut self) -> Result<u64, String> {
        let start = self.pos;
        while let Some(b) = self.peek_byte() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err("expected unsigned integer".to_string());
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "invalid integer bytes".to_string())?;
        text.parse::<u64>()
            .map_err(|_| format!("invalid u64 literal '{}'", text))
    }

    fn parse_shard_array(&mut self) -> Result<Vec<ShardEntry>, String> {
        self.expect_byte(b'[')?;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek_byte() == Some(b']') {
            self.pos += 1;
            return Ok(entries);
        }

        loop {
            self.skip_ws();
            entries.push(self.parse_shard_entry()?);
            self.skip_ws();
            match self.peek_byte() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(entries);
                }
                _ => return Err("expected ',' or ']' in shards array".to_string()),
            }
        }
    }

    fn parse_shard_entry(&mut self) -> Result<ShardEntry, String> {
        self.expect_byte(b'{')?;
        let mut id = None;
        let mut file = None;
        let mut param_delta = None;
        let mut quant = None;
        let mut bytes = None;

        self.skip_ws();
        if self.peek_byte() != Some(b'}') {
            loop {
                self.skip_ws();
                let key = self.parse_string()?;
                self.skip_ws();
                self.expect_byte(b':')?;
                self.skip_ws();

                match key.as_str() {
                    "id" => id = Some(self.parse_string()?),
                    "file" => file = Some(self.parse_string()?),
                    "param_delta" => param_delta = Some(self.parse_u64()?),
                    "quant" => quant = Some(self.parse_string()?),
                    "bytes" => bytes = Some(self.parse_u64()?),
                    other => return Err(format!("unexpected shard field '{}'", other)),
                }

                self.skip_ws();
                match self.peek_byte() {
                    Some(b',') => self.pos += 1,
                    Some(b'}') => break,
                    _ => return Err("expected ',' or '}' in shard object".to_string()),
                }
            }
        }
        self.expect_byte(b'}')?;

        Ok(ShardEntry {
            id: id.ok_or_else(|| "missing shard field 'id'".to_string())?,
            file: file.ok_or_else(|| "missing shard field 'file'".to_string())?,
            param_delta: param_delta
                .ok_or_else(|| "missing shard field 'param_delta'".to_string())?,
            quant: quant.ok_or_else(|| "missing shard field 'quant'".to_string())?,
            bytes: bytes.ok_or_else(|| "missing shard field 'bytes'".to_string())?,
        })
    }
}
