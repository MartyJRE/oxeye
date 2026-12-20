//! Parser for `java.util.Properties.load(Reader)`, including its line-reader quirks.

use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MalformedUnicodeEscape;

impl fmt::Display for MalformedUnicodeEscape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Malformed \\uxxxx encoding.")
    }
}

impl std::error::Error for MalformedUnicodeEscape {}

pub fn parse(text: &str) -> Result<HashMap<String, String>, MalformedUnicodeEscape> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut reader = LineReader { input: &units, pos: 0 };
    let mut map = HashMap::new();
    while let Some(line) = reader.read_line() {
        let (key, value) = split_key_value(&line);
        map.insert(load_convert(key)?, load_convert(value)?);
    }
    Ok(map)
}

struct LineReader<'a> {
    input: &'a [u16],
    pos: usize,
}

const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;
const BACKSLASH: u16 = b'\\' as u16;

fn is_blank(c: u16) -> bool {
    c == b' ' as u16 || c == b'\t' as u16 || c == 0x0c
}

impl LineReader<'_> {
    /// Mirrors `Properties.LineReader.readLine`: returns the logical line with continuations joined.
    fn read_line(&mut self) -> Option<Vec<u16>> {
        let mut buf: Vec<u16> = Vec::new();
        let mut skip_white_space = true;
        let mut is_comment_line = false;
        let mut is_new_line = true;
        let mut appended_line_begin = false;
        let mut preceding_backslash = false;
        let mut skip_lf = false;
        loop {
            let Some(&c) = self.input.get(self.pos) else {
                if buf.is_empty() || is_comment_line {
                    return None;
                }
                if preceding_backslash {
                    buf.pop();
                }
                return Some(buf);
            };
            self.pos += 1;
            if skip_lf {
                skip_lf = false;
                if c == LF {
                    continue;
                }
            }
            if skip_white_space {
                if is_blank(c) {
                    continue;
                }
                if !appended_line_begin && (c == CR || c == LF) {
                    continue;
                }
                skip_white_space = false;
                appended_line_begin = false;
            }
            if is_new_line {
                is_new_line = false;
                if c == b'#' as u16 || c == b'!' as u16 {
                    is_comment_line = true;
                    continue;
                }
            }
            if c != LF && c != CR {
                buf.push(c);
                preceding_backslash = c == BACKSLASH && !preceding_backslash;
                continue;
            }
            if is_comment_line || buf.is_empty() {
                is_comment_line = false;
                is_new_line = true;
                skip_white_space = true;
                buf.clear();
                continue;
            }
            if self.pos >= self.input.len() {
                if preceding_backslash {
                    buf.pop();
                }
                return Some(buf);
            }
            if preceding_backslash {
                buf.pop();
                skip_white_space = true;
                appended_line_begin = true;
                preceding_backslash = false;
                if c == CR {
                    skip_lf = true;
                }
            } else {
                return Some(buf);
            }
        }
    }
}

fn split_key_value(line: &[u16]) -> (&[u16], &[u16]) {
    let mut key_len = 0;
    let mut value_start = line.len();
    let mut has_sep = false;
    let mut preceding_backslash = false;
    while key_len < line.len() {
        let c = line[key_len];
        if (c == b'=' as u16 || c == b':' as u16) && !preceding_backslash {
            value_start = key_len + 1;
            has_sep = true;
            break;
        } else if is_blank(c) && !preceding_backslash {
            value_start = key_len + 1;
            break;
        }
        preceding_backslash = c == BACKSLASH && !preceding_backslash;
        key_len += 1;
    }
    while value_start < line.len() {
        let c = line[value_start];
        if !is_blank(c) {
            if !has_sep && (c == b'=' as u16 || c == b':' as u16) {
                has_sep = true;
            } else {
                break;
            }
        }
        value_start += 1;
    }
    (&line[..key_len], &line[value_start..])
}

fn load_convert(input: &[u16]) -> Result<String, MalformedUnicodeEscape> {
    let mut out: Vec<u16> = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let c = input[i];
        i += 1;
        if c != BACKSLASH {
            out.push(c);
            continue;
        }
        let Some(&e) = input.get(i) else { break };
        i += 1;
        if e == b'u' as u16 {
            let mut value: u16 = 0;
            for _ in 0..4 {
                let digit = input
                    .get(i)
                    .and_then(|&d| char::from_u32(d as u32))
                    .and_then(|d| d.to_digit(16))
                    .ok_or(MalformedUnicodeEscape)?;
                value = (value << 4) | digit as u16;
                i += 1;
            }
            out.push(value);
        } else {
            out.push(match e {
                x if x == b't' as u16 => b'\t' as u16,
                x if x == b'r' as u16 => CR,
                x if x == b'n' as u16 => LF,
                x if x == b'f' as u16 => 0x0c,
                x => x,
            });
        }
    }
    Ok(String::from_utf16_lossy(&out))
}
