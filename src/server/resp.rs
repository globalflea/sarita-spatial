// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0
// <https://www.apache.org/licenses/LICENSE-2.0>

//! Redis Serialization Protocol (RESP) wire codec and frame parser.
//!
//! Implements serialization for Redis/Tile38-compatible RESP wire formats
//! and zero-copy command line framing for telnet and binary clients.

use bytes::{Buf, BytesMut};

use crate::error::SpatialError;

/// RESP data types for wire serialization and response encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RespValue {
    /// Simple string: `+<str>\r\n`
    SimpleString(String),
    /// Error message: `-ERR <str>\r\n`
    Error(String),
    /// 64-bit integer: `:<int>\r\n`
    Integer(i64),
    /// Bulk string with optional payload: `$<len>\r\n<data>\r\n` or `$-1\r\n`
    BulkString(Option<Vec<u8>>),
    /// Array of RESP values: `*<len>\r\n...` or `*-1\r\n`
    Array(Option<Vec<RespValue>>),
}

impl RespValue {
    /// Creates a successful `+OK\r\n` simple string.
    #[must_use]
    pub fn ok() -> Self {
        Self::SimpleString("OK".to_string())
    }

    /// Creates a `+PONG\r\n` simple string.
    #[must_use]
    pub fn pong() -> Self {
        Self::SimpleString("PONG".to_string())
    }

    /// Creates a null bulk string `$-1\r\n`.
    #[must_use]
    pub fn null() -> Self {
        Self::BulkString(None)
    }

    /// Encodes this RESP value into a byte buffer.
    pub fn encode(&self, dst: &mut BytesMut) {
        match self {
            Self::SimpleString(s) => {
                dst.extend_from_slice(b"+");
                dst.extend_from_slice(s.as_bytes());
                dst.extend_from_slice(b"\r\n");
            }
            Self::Error(e) => {
                dst.extend_from_slice(b"-");
                if !e.starts_with("ERR") {
                    dst.extend_from_slice(b"ERR ");
                }
                dst.extend_from_slice(e.as_bytes());
                dst.extend_from_slice(b"\r\n");
            }
            Self::Integer(val) => {
                dst.extend_from_slice(b":");
                dst.extend_from_slice(val.to_string().as_bytes());
                dst.extend_from_slice(b"\r\n");
            }
            Self::BulkString(None) => {
                dst.extend_from_slice(b"$-1\r\n");
            }
            Self::BulkString(Some(bytes)) => {
                dst.extend_from_slice(b"$");
                dst.extend_from_slice(bytes.len().to_string().as_bytes());
                dst.extend_from_slice(b"\r\n");
                dst.extend_from_slice(bytes);
                dst.extend_from_slice(b"\r\n");
            }
            Self::Array(None) => {
                dst.extend_from_slice(b"*-1\r\n");
            }
            Self::Array(Some(items)) => {
                dst.extend_from_slice(b"*");
                dst.extend_from_slice(items.len().to_string().as_bytes());
                dst.extend_from_slice(b"\r\n");
                for item in items {
                    item.encode(dst);
                }
            }
        }
    }

    /// Serializes this value to a standalone byte vector.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut buf = BytesMut::new();
        self.encode(&mut buf);
        buf.to_vec()
    }
}

/// Zero-copy streaming parser for RESP arrays and inline command lines.
#[derive(Debug, Default)]
pub struct RespParser;

impl RespParser {
    /// Attempts to parse a single command (represented as a list of argument strings)
    /// from the incoming byte buffer.
    ///
    /// # Errors
    /// Returns `SpatialError::ProtocolError` if the incoming bytes violate the RESP protocol or utf-8 encoding.
    pub fn parse(src: &mut BytesMut) -> Result<Option<Vec<String>>, SpatialError> {
        if src.is_empty() {
            return Ok(None);
        }

        if src[0] == b'*' {
            Self::parse_resp_array(src)
        } else {
            Self::parse_inline_line(src)
        }
    }

    fn parse_inline_line(src: &mut BytesMut) -> Result<Option<Vec<String>>, SpatialError> {
        let Some(pos) = src.windows(2).position(|w| w == b"\r\n") else {
            if let Some(pos) = src.iter().position(|&b| b == b'\n') {
                let line_bytes = src.split_to(pos);
                src.advance(1); // consume '\n'
                let line = std::str::from_utf8(&line_bytes)
                    .map_err(|e| SpatialError::ProtocolError(e.to_string()))?;
                return Ok(Some(Self::tokenize_line(line)));
            }
            return Ok(None);
        };

        let line_bytes = src.split_to(pos);
        src.advance(2); // consume '\r\n'
        let line = std::str::from_utf8(&line_bytes)
            .map_err(|e| SpatialError::ProtocolError(e.to_string()))?;
        Ok(Some(Self::tokenize_line(line)))
    }

    /// Splits a command line into token arguments, preserving quoted strings.
    #[must_use]
    pub fn tokenize_line(line: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        let mut current = String::new();
        let mut in_quotes = false;
        let mut quote_char = ' ';

        for ch in line.chars() {
            match ch {
                '"' | '\'' if !in_quotes => {
                    in_quotes = true;
                    quote_char = ch;
                }
                c if in_quotes && c == quote_char => {
                    in_quotes = false;
                }
                c if in_quotes => {
                    current.push(c);
                }
                ' ' | '\t' if !current.is_empty() => {
                    tokens.push(std::mem::take(&mut current));
                }
                ' ' | '\t' => {}
                c => {
                    current.push(c);
                }
            }
        }
        if !current.is_empty() {
            tokens.push(current);
        }
        tokens
    }

    fn parse_resp_array(src: &mut BytesMut) -> Result<Option<Vec<String>>, SpatialError> {
        let Some(crlf_pos) = src.windows(2).position(|w| w == b"\r\n") else {
            return Ok(None);
        };

        let count_str = std::str::from_utf8(&src[1..crlf_pos])
            .map_err(|e| SpatialError::ProtocolError(e.to_string()))?;
        let count: i64 = count_str
            .parse()
            .map_err(|_| SpatialError::ProtocolError("Invalid RESP array count".to_string()))?;

        if count <= 0 {
            src.advance(crlf_pos + 2);
            return Ok(Some(Vec::new()));
        }

        let num_elements = count as usize;
        let mut offset = crlf_pos + 2;
        let mut elements = Vec::with_capacity(num_elements);

        for _ in 0..num_elements {
            if offset >= src.len() || src[offset] != b'$' {
                return Ok(None);
            }

            let slice = &src[offset..];
            let Some(len_crlf) = slice.windows(2).position(|w| w == b"\r\n") else {
                return Ok(None);
            };

            let len_str = std::str::from_utf8(&slice[1..len_crlf])
                .map_err(|e| SpatialError::ProtocolError(e.to_string()))?;
            let bulk_len: i64 = len_str
                .parse()
                .map_err(|_| SpatialError::ProtocolError("Invalid bulk length".to_string()))?;

            if bulk_len < 0 {
                offset += len_crlf + 2;
                elements.push(String::new());
                continue;
            }

            let ulen = bulk_len as usize;
            let str_start = offset + len_crlf + 2;
            let str_end = str_start + ulen;

            if str_end + 2 > src.len() {
                return Ok(None);
            }
            if &src[str_end..str_end + 2] != b"\r\n" {
                return Err(SpatialError::ProtocolError(
                    "Missing CRLF in bulk string".to_string(),
                ));
            }

            let str_val = std::str::from_utf8(&src[str_start..str_end])
                .map_err(|e| SpatialError::ProtocolError(e.to_string()))?;
            elements.push(str_val.to_string());
            offset = str_end + 2;
        }

        src.advance(offset);
        Ok(Some(elements))
    }
}
