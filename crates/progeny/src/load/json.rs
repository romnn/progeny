//! What a loaded JSON value no longer shows of its document.

use std::collections::BTreeMap;

use serde_json::Value;

use super::number::{self, Held};
use super::repeated_key;
use crate::diag::{Ctx, JsonPointer};

/// Where the scan is: inside an object, under its current key, or an array, at an index.
enum Frame {
    Object {
        key: Option<String>,
        /// How often it has written each key.
        written: BTreeMap<String, usize>,
    },
    Array {
        index: usize,
    },
}

fn location(frames: &[Frame]) -> JsonPointer {
    let mut pointer = JsonPointer::root();
    for frame in frames {
        match frame {
            Frame::Object { key: Some(key), .. } => pointer.push(key.clone()),
            Frame::Object { key: None, .. } => {}
            Frame::Array { index } => pointer.push(index.to_string()),
        }
    }
    pointer
}

/// Report every key that an object writes more than once, and every number the model holds only as a
/// nearest value.
///
/// `input` has parsed as JSON already, so this reads only as much of the grammar as it takes to
/// know where each key and number literal sits.
/// Each literal is parsed again on its own, by the parser that produced the loaded value, so the
/// finding is about the number the model holds.
pub(super) fn report_losses(input: &[u8], ctx: &mut Ctx) {
    let mut frames: Vec<Frame> = Vec::new();
    // Whether the next string in an object is a key rather than a value.
    let mut expecting_key = false;
    let mut at = 0;
    while let Some(&byte) = input.get(at) {
        match byte {
            b'{' => {
                frames.push(Frame::Object {
                    key: None,
                    written: BTreeMap::new(),
                });
                expecting_key = true;
                at += 1;
            }
            b'[' => {
                frames.push(Frame::Array { index: 0 });
                expecting_key = false;
                at += 1;
            }
            b'}' | b']' => {
                frames.pop();
                expecting_key = false;
                at += 1;
            }
            b',' => {
                match frames.last_mut() {
                    Some(Frame::Array { index }) => *index += 1,
                    Some(Frame::Object { key, .. }) => {
                        *key = None;
                        expecting_key = true;
                    }
                    None => {}
                }
                at += 1;
            }
            b':' => {
                expecting_key = false;
                at += 1;
            }
            b'"' => {
                // The closing quote is the first one no backslash escapes.
                let mut end = at + 1;
                while let Some(&inner) = input.get(end) {
                    match inner {
                        b'\\' => end += 2,
                        b'"' => break,
                        _ => end += 1,
                    }
                }
                let text = input.get(at..=end).unwrap_or_default();
                if expecting_key
                    && let Some(Frame::Object { key, written }) = frames.last_mut()
                    && let Ok(name) = serde_json::from_slice::<String>(text)
                {
                    let times = written.entry(name.clone()).or_default();
                    *times += 1;
                    let is_repeated = *times == 2;
                    *key = Some(name);
                    if is_repeated {
                        ctx.report(repeated_key(location(&frames)));
                    }
                }
                at = end + 1;
            }
            b'-' | b'0'..=b'9' => {
                let end = input
                    .get(at..)
                    .unwrap_or_default()
                    .iter()
                    .position(|byte| {
                        !matches!(byte, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                    })
                    .map_or(input.len(), |length| at + length);
                let literal = std::str::from_utf8(input.get(at..end).unwrap_or_default());
                // With arbitrary precision every literal is exact.
                if cfg!(not(feature = "exact-numbers"))
                    && let Ok(literal) = literal
                    && let Held::Rounded(number) = number::hold(literal)
                {
                    ctx.report(number::rounded(
                        location(&frames),
                        literal,
                        &Value::Number(number),
                    ));
                }
                at = end;
            }
            // Whitespace and the letters of `true`, `false` and `null`
            _ => at += 1,
        }
    }
}
