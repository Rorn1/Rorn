use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StringError {
    InvalidUtf8 { valid_up_to: usize },
    InvalidRange,
    NotCharBoundary { index: usize },
    MissingFormatArgument { index: usize },
    ExtraFormatArguments { count: usize },
    InvalidFormatBrace { index: usize },
}

impl fmt::Display for StringError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8 { valid_up_to } => {
                write!(formatter, "invalid UTF-8 at byte {}", valid_up_to)
            }
            Self::InvalidRange => formatter.write_str("string slice range is invalid"),
            Self::NotCharBoundary { index } => {
                write!(formatter, "byte index {} is not a UTF-8 character boundary", index)
            }
            Self::MissingFormatArgument { index } => {
                write!(formatter, "format placeholder {} has no argument", index)
            }
            Self::ExtraFormatArguments { count } => {
                write!(formatter, "{} unused format arguments", count)
            }
            Self::InvalidFormatBrace { index } => {
                write!(formatter, "unmatched format brace at byte {}", index)
            }
        }
    }
}

impl std::error::Error for StringError {}

pub fn from_utf8(bytes: &[u8]) -> Result<&str, StringError> {
    std::str::from_utf8(bytes).map_err(|error| StringError::InvalidUtf8 {
        valid_up_to: error.valid_up_to(),
    })
}

pub fn char_len(value: &str) -> usize {
    value.chars().count()
}

pub fn slice_bytes(value: &str, start: usize, end: usize) -> Result<&str, StringError> {
    if start > end || end > value.len() {
        return Err(StringError::InvalidRange);
    }
    if !value.is_char_boundary(start) {
        return Err(StringError::NotCharBoundary { index: start });
    }
    if !value.is_char_boundary(end) {
        return Err(StringError::NotCharBoundary { index: end });
    }
    Ok(&value[start..end])
}

pub fn slice_chars(value: &str, start: usize, end: usize) -> Result<&str, StringError> {
    if start > end {
        return Err(StringError::InvalidRange);
    }
    let byte_start = value
        .char_indices()
        .nth(start)
        .map(|(index, _)| index)
        .or_else(|| (start == char_len(value)).then_some(value.len()))
        .ok_or(StringError::InvalidRange)?;
    let byte_end = value
        .char_indices()
        .nth(end)
        .map(|(index, _)| index)
        .or_else(|| (end == char_len(value)).then_some(value.len()))
        .ok_or(StringError::InvalidRange)?;
    Ok(&value[byte_start..byte_end])
}

pub fn split<'a>(value: &'a str, delimiter: &str) -> Vec<&'a str> {
    value.split(delimiter).collect()
}

pub fn join(parts: &[&str], separator: &str) -> String {
    parts.join(separator)
}

pub fn format_fields(template: &str, arguments: &[&str]) -> Result<String, StringError> {
    let mut output = String::with_capacity(template.len());
    let mut chars = template.char_indices().peekable();
    let mut argument_index = 0;
    while let Some((index, ch)) = chars.next() {
        match ch {
            '{' => match chars.next() {
                Some((_, '{')) => output.push('{'),
                Some((_, '}')) => {
                    let argument = arguments
                        .get(argument_index)
                        .ok_or(StringError::MissingFormatArgument {
                            index: argument_index,
                        })?;
                    output.push_str(argument);
                    argument_index += 1;
                }
                _ => return Err(StringError::InvalidFormatBrace { index }),
            },
            '}' => match chars.next() {
                Some((_, '}')) => output.push('}'),
                _ => return Err(StringError::InvalidFormatBrace { index }),
            },
            _ => output.push(ch),
        }
    }
    if argument_index != arguments.len() {
        return Err(StringError::ExtraFormatArguments {
            count: arguments.len() - argument_index,
        });
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::{char_len, format_fields, from_utf8, join, slice_bytes, slice_chars, split, StringError};

    #[test]
    fn utf8_slicing_uses_character_boundaries() {
        let value = "Rørn🙂";
        assert_eq!(char_len(value), 5);
        assert_eq!(slice_chars(value, 1, 4), Ok("ørn"));
        assert_eq!(slice_bytes(value, 1, 2), Err(StringError::NotCharBoundary { index: 2 }));
        assert_eq!(slice_chars(value, 0, 6), Err(StringError::InvalidRange));
    }

    #[test]
    fn utf8_validation_reports_invalid_input() {
        assert_eq!(
            from_utf8(&[0x66, 0x80]),
            Err(StringError::InvalidUtf8 { valid_up_to: 1 })
        );
    }

    #[test]
    fn split_join_and_format_are_consistent() {
        assert_eq!(split("a,b,c", ","), ["a", "b", "c"]);
        assert_eq!(join(&["a", "b"], "::"), "a::b");
        assert_eq!(
            format_fields("{{{}}}", &["ok"]),
            Ok("{ok}".to_string())
        );
        assert!(format_fields("{}", &[]).is_err());
    }
}