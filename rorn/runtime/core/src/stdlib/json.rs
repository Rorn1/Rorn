use std::collections::BTreeMap;
use std::fmt;

const MAX_DEPTH: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    pub offset: usize,
    pub message: String,
}

impl JsonError {
    fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
        }
    }
}

impl fmt::Display for JsonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "JSON error at byte {}: {}", self.offset, self.message)
    }
}

impl std::error::Error for JsonError {}

pub fn parse(input: &str) -> Result<Value, JsonError> {
    let mut parser = Parser {
        input,
        position: 0,
    };
    let value = parser.parse_value(0)?;
    parser.skip_whitespace();
    if parser.position != input.len() {
        return Err(JsonError::new(parser.position, "trailing characters"));
    }
    Ok(value)
}

pub fn parse_bytes(input: &[u8]) -> Result<Value, JsonError> {
    let text = std::str::from_utf8(input).map_err(|error| {
        JsonError::new(error.valid_up_to(), "input is not valid UTF-8")
    })?;
    parse(text)
}

pub fn serialize(value: &Value) -> Result<String, JsonError> {
    let mut output = String::new();
    write_value(value, &mut output, 0)?;
    Ok(output)
}

fn write_value(value: &Value, output: &mut String, depth: usize) -> Result<(), JsonError> {
    if depth > MAX_DEPTH {
        return Err(JsonError::new(0, "maximum nesting depth exceeded"));
    }
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(true) => output.push_str("true"),
        Value::Bool(false) => output.push_str("false"),
        Value::Number(number) => {
            if !valid_number(number.as_bytes()) {
                return Err(JsonError::new(0, "invalid JSON number"));
            }
            output.push_str(number);
        }
        Value::String(string) => write_string(string, output),
        Value::Array(values) => {
            output.push('[');
            for (index, item) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_value(item, output, depth + 1)?;
            }
            output.push(']');
        }
        Value::Object(values) => {
            output.push('{');
            for (index, (key, item)) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_string(key, output);
                output.push(':');
                write_value(item, output, depth + 1)?;
            }
            output.push('}');
        }
    }
    Ok(())
}

fn write_string(value: &str, output: &mut String) {
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\u{08}' => output.push_str("\\b"),
            '\u{0C}' => output.push_str("\\f"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character <= '\u{1F}' => {
                use std::fmt::Write as _;
                let _ = write!(output, "\\u{:04x}", character as u32);
            }
            character => output.push(character),
        }
    }
    output.push('"');
}

struct Parser<'a> {
    input: &'a str,
    position: usize,
}

impl Parser<'_> {
    fn parse_value(&mut self, depth: usize) -> Result<Value, JsonError> {
        if depth > MAX_DEPTH {
            return Err(JsonError::new(
                self.position,
                "maximum nesting depth exceeded",
            ));
        }
        self.skip_whitespace();
        match self.peek() {
            Some(b'n') => {
                self.consume_literal(b"null")?;
                Ok(Value::Null)
            }
            Some(b't') => {
                self.consume_literal(b"true")?;
                Ok(Value::Bool(true))
            }
            Some(b'f') => {
                self.consume_literal(b"false")?;
                Ok(Value::Bool(false))
            }
            Some(b'"') => self.parse_string().map(Value::String),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(Value::Number),
            Some(_) => Err(JsonError::new(self.position, "expected a JSON value")),
            None => Err(JsonError::new(self.position, "unexpected end of input")),
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.position += 1;
        self.skip_whitespace();
        let mut values = Vec::new();
        if self.consume_byte(b']') {
            return Ok(Value::Array(values));
        }
        loop {
            values.push(self.parse_value(depth)?);
            self.skip_whitespace();
            if self.consume_byte(b']') {
                return Ok(Value::Array(values));
            }
            if !self.consume_byte(b',') {
                return Err(JsonError::new(self.position, "expected ',' or ']'"));
            }
            self.skip_whitespace();
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.position += 1;
        self.skip_whitespace();
        let mut values = BTreeMap::new();
        if self.consume_byte(b'}') {
            return Ok(Value::Object(values));
        }
        loop {
            if self.peek() != Some(b'"') {
                return Err(JsonError::new(self.position, "expected an object key"));
            }
            let key_offset = self.position;
            let key = self.parse_string()?;
            self.skip_whitespace();
            if !self.consume_byte(b':') {
                return Err(JsonError::new(self.position, "expected ':' after object key"));
            }
            let value = self.parse_value(depth)?;
            if values.insert(key.clone(), value).is_some() {
                return Err(JsonError::new(
                    key_offset,
                    format!("duplicate object key '{}'", key),
                ));
            }
            self.skip_whitespace();
            if self.consume_byte(b'}') {
                return Ok(Value::Object(values));
            }
            if !self.consume_byte(b',') {
                return Err(JsonError::new(self.position, "expected ',' or '}'"));
            }
            self.skip_whitespace();
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        self.position += 1;
        let mut output = String::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err(JsonError::new(self.position, "unterminated string"));
            };
            match byte {
                b'"' => {
                    self.position += 1;
                    return Ok(output);
                }
                b'\\' => {
                    self.position += 1;
                    let Some(escape) = self.peek() else {
                        return Err(JsonError::new(self.position, "incomplete string escape"));
                    };
                    self.position += 1;
                    match escape {
                        b'"' => output.push('"'),
                        b'\\' => output.push('\\'),
                        b'/' => output.push('/'),
                        b'b' => output.push('\u{08}'),
                        b'f' => output.push('\u{0C}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        b'u' => {
                            self.position -= 2;
                            output.push(self.parse_unicode_escape()?);
                        }
                        _ => {
                            return Err(JsonError::new(
                                self.position - 1,
                                "invalid string escape",
                            ))
                        }
                    }
                }
                0x00..=0x1F => {
                    return Err(JsonError::new(
                        self.position,
                        "unescaped control character in string",
                    ))
                }
                _ => {
                    let character = self.input[self.position..]
                        .chars()
                        .next()
                        .ok_or_else(|| JsonError::new(self.position, "invalid UTF-8 string"))?;
                    output.push(character);
                    self.position += character.len_utf8();
                }
            }
        }
    }

    fn parse_unicode_escape(&mut self) -> Result<char, JsonError> {
        let start = self.position;
        if self.input.as_bytes().get(self.position..self.position + 2) != Some(b"\\u") {
            return Err(JsonError::new(self.position, "expected Unicode escape"));
        }
        self.position += 2;
        let first = self.parse_hex_code_unit()?;
        let codepoint = match first {
            0xD800..=0xDBFF => {
                if self.input.as_bytes().get(self.position..self.position + 2) != Some(b"\\u") {
                    return Err(JsonError::new(start, "high surrogate missing low surrogate"));
                }
                self.position += 2;
                let second = self.parse_hex_code_unit()?;
                if !(0xDC00..=0xDFFF).contains(&second) {
                    return Err(JsonError::new(start, "invalid low surrogate"));
                }
                0x10000 + (((first as u32 - 0xD800) << 10) | (second as u32 - 0xDC00))
            }
            0xDC00..=0xDFFF => {
                return Err(JsonError::new(start, "unexpected low surrogate"));
            }
            value => value as u32,
        };
        char::from_u32(codepoint)
            .ok_or_else(|| JsonError::new(start, "invalid Unicode scalar value"))
    }

    fn parse_hex_code_unit(&mut self) -> Result<u16, JsonError> {
        let start = self.position;
        let end = start
            .checked_add(4)
            .ok_or_else(|| JsonError::new(start, "Unicode escape offset overflow"))?;
        let digits = self
            .input
            .as_bytes()
            .get(start..end)
            .ok_or_else(|| JsonError::new(start, "truncated Unicode escape"))?;
        let mut value = 0u16;
        for &digit in digits {
            let nibble = match digit {
                b'0'..=b'9' => digit - b'0',
                b'a'..=b'f' => digit - b'a' + 10,
                b'A'..=b'F' => digit - b'A' + 10,
                _ => return Err(JsonError::new(start, "invalid hexadecimal Unicode escape")),
            };
            value = (value << 4) | nibble as u16;
        }
        self.position = end;
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<String, JsonError> {
        let start = self.position;
        let bytes = self.input.as_bytes();
        if self.consume_byte(b'-') && self.position >= bytes.len() {
            return Err(JsonError::new(self.position, "incomplete number"));
        }
        match self.peek() {
            Some(b'0') => {
                self.position += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(JsonError::new(self.position, "leading zero in number"));
                }
            }
            Some(b'1'..=b'9') => {
                self.position += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.position += 1;
                }
            }
            _ => return Err(JsonError::new(self.position, "invalid integer part")),
        }
        if self.consume_byte(b'.') {
            let fraction_start = self.position;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.position += 1;
            }
            if fraction_start == self.position {
                return Err(JsonError::new(self.position, "fraction requires a digit"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.position += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.position += 1;
            }
            let exponent_start = self.position;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.position += 1;
            }
            if exponent_start == self.position {
                return Err(JsonError::new(self.position, "exponent requires a digit"));
            }
        }
        Ok(self.input[start..self.position].to_string())
    }

    fn consume_literal(&mut self, literal: &[u8]) -> Result<(), JsonError> {
        let end = self.position + literal.len();
        if self.input.as_bytes().get(self.position..end) == Some(literal) {
            self.position = end;
            Ok(())
        } else {
            Err(JsonError::new(self.position, "invalid JSON literal"))
        }
    }

    fn consume_byte(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.as_bytes().get(self.position).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.position += 1;
        }
    }
}

fn valid_number(bytes: &[u8]) -> bool {
    let Ok(input) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut parser = Parser {
        input,
        position: 0,
    };
    parser.parse_number().is_ok() && parser.position == input.len()
}

#[cfg(test)]
mod tests {
    use super::{parse, parse_bytes, serialize, JsonError, Value};
    use std::collections::BTreeMap;

    #[test]
    fn parser_and_serializer_are_deterministic() {
        let value = parse(r#"{"z":1,"a":[true,"Rorn🙂"]}"#).expect("parse JSON");
        assert_eq!(
            serialize(&value).expect("serialize"),
            r#"{"a":[true,"Rorn🙂"],"z":1}"#
        );
        assert_eq!(parse(&serialize(&value).expect("serialize")).expect("round trip"), value);
    }

    #[test]
    fn rejects_invalid_utf8_duplicate_keys_and_bad_surrogates() {
        assert_eq!(
            parse_bytes(&[b'"', 0xFF, b'"']).unwrap_err(),
            JsonError {
                offset: 1,
                message: "input is not valid UTF-8".to_string()
            }
        );
        assert!(parse(r#"{"a":1,"a":2}"#)
            .unwrap_err()
            .message
            .contains("duplicate"));
        assert!(parse(r#""\uD800""#)
            .unwrap_err()
            .message
            .contains("surrogate"));
    }

    #[test]
    fn rejects_invalid_numbers_and_excessive_depth() {
        assert!(parse("01").is_err());
        assert!(parse("[1.]").is_err());
        let nested = format!("{}0{}", "[".repeat(130), "]".repeat(130));
        assert!(parse(&nested)
            .unwrap_err()
            .message
            .contains("nesting depth"));
    }

    #[test]
    fn serializer_validates_publicly_constructed_values() {
        let mut object = BTreeMap::new();
        object.insert("bad".to_string(), Value::Number("01".to_string()));
        assert!(serialize(&Value::Object(object)).is_err());
    }
}