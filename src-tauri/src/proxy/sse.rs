#[inline]
pub(crate) fn strip_sse_field<'a>(line: &'a str, field: &str) -> Option<&'a str> {
    line.strip_prefix(&format!("{field}: "))
        .or_else(|| line.strip_prefix(&format!("{field}:")))
}

#[inline]
pub(crate) fn take_sse_block(buffer: &mut String) -> Option<String> {
    let mut best: Option<(usize, usize)> = None;

    for (delimiter, len) in [("\r\n\r\n", 4usize), ("\n\n", 2usize)] {
        if let Some(pos) = buffer.find(delimiter) {
            if match best {
                Some((best_pos, _)) => pos < best_pos,
                None => true,
            } {
                best = Some((pos, len));
            }
        }
    }

    let (pos, len) = best?;
    let block = buffer[..pos].to_string();
    buffer.drain(..pos + len);
    Some(block)
}

/// Incremental SSE parser for long-lived streams.
///
/// Unlike a `String::drain` per event, this retains a consumed offset and only
/// compacts once a substantial prefix has accumulated, so a network chunk with
/// many events does not repeatedly move the remaining bytes.
#[derive(Default)]
pub(crate) struct SseBuffer {
    text: String,
    utf8_remainder: Vec<u8>,
    consumed: usize,
    scan_from: usize,
}

impl SseBuffer {
    const COMPACT_THRESHOLD: usize = 64 * 1024;

    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push_bytes(&mut self, bytes: &[u8]) {
        self.compact_if_needed();
        append_utf8_safe(&mut self.text, &mut self.utf8_remainder, bytes);
    }

    pub(crate) fn push_str(&mut self, text: &str) {
        self.compact_if_needed();
        self.text.push_str(text);
    }

    pub(crate) fn next_block(&mut self) -> Option<String> {
        let from = self.scan_from.max(self.consumed);
        let bytes = self.text.as_bytes();
        let delimiter = (from..bytes.len()).find_map(|at| {
            if bytes[at..].starts_with(b"\n\n") {
                Some((at, 2))
            } else if bytes[at..].starts_with(b"\r\n\r\n") {
                Some((at, 4))
            } else {
                None
            }
        });
        let Some((position, delimiter_len)) = delimiter else {
            self.scan_from = self.resume_offset();
            return None;
        };

        let block = self.text[self.consumed..position].to_string();
        self.consumed = position + delimiter_len;
        self.scan_from = self.consumed;
        self.compact_if_needed();
        Some(block)
    }

    /// The not-yet-consumed text (excluding an incomplete UTF-8 suffix).
    pub(crate) fn pending(&self) -> &str {
        &self.text[self.consumed..]
    }

    pub(crate) fn pending_len(&self) -> usize {
        self.text.len().saturating_sub(self.consumed)
    }

    pub(crate) fn utf8_remainder_len(&self) -> usize {
        self.utf8_remainder.len()
    }

    /// Finish the input using the same lossy replacement behavior as the
    /// previous stream collectors, then return the unconsumed tail.
    pub(crate) fn finish_pending(&mut self) -> String {
        if !self.utf8_remainder.is_empty() {
            self.text
                .push_str(&String::from_utf8_lossy(&self.utf8_remainder));
            self.utf8_remainder.clear();
        }
        if self.consumed != 0 {
            self.text.drain(..self.consumed);
        }
        self.consumed = 0;
        self.scan_from = 0;
        std::mem::take(&mut self.text)
    }

    fn resume_offset(&self) -> usize {
        let mut offset = self.text.len().saturating_sub(3).max(self.consumed);
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        offset
    }

    fn compact_if_needed(&mut self) {
        if self.consumed >= Self::COMPACT_THRESHOLD && self.consumed >= self.text.len() / 2 {
            let consumed = self.consumed;
            self.text.drain(..consumed);
            self.consumed = 0;
            self.scan_from = self.scan_from.saturating_sub(consumed);
        }
    }
}

pub(crate) fn append_utf8_safe(buffer: &mut String, remainder: &mut Vec<u8>, new_bytes: &[u8]) {
    let (owned, bytes): (Option<Vec<u8>>, &[u8]) = if remainder.is_empty() {
        (None, new_bytes)
    } else if remainder.len() > 3 {
        buffer.push_str(&String::from_utf8_lossy(remainder));
        remainder.clear();
        (None, new_bytes)
    } else {
        let mut combined = std::mem::take(remainder);
        combined.extend_from_slice(new_bytes);
        (Some(combined), &[])
    };
    let input = owned.as_deref().unwrap_or(bytes);

    let mut pos = 0;
    loop {
        match std::str::from_utf8(&input[pos..]) {
            Ok(valid) => {
                buffer.push_str(valid);
                return;
            }
            Err(error) => {
                let valid_up_to = pos + error.valid_up_to();
                let valid_slice = &input[pos..valid_up_to];
                match std::str::from_utf8(valid_slice) {
                    Ok(valid) => buffer.push_str(valid),
                    Err(_) => buffer.push_str(&String::from_utf8_lossy(valid_slice)),
                }

                if let Some(invalid_len) = error.error_len() {
                    buffer.push('\u{FFFD}');
                    pos = valid_up_to + invalid_len;
                } else {
                    *remainder = input[valid_up_to..].to_vec();
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incremental_buffer_matches_existing_delimiters_at_every_split() {
        let input = "data: 你好\r\n\r\ndata: two\n\ndata: third\r\rstill pending";
        for split in 0..=input.len() {
            let mut buffer = SseBuffer::new();
            let mut actual = Vec::new();
            for bytes in [&input.as_bytes()[..split], &input.as_bytes()[split..]] {
                buffer.push_bytes(bytes);
                while let Some(block) = buffer.next_block() {
                    actual.push(block);
                }
            }
            assert_eq!(actual, ["data: 你好", "data: two"], "split {split}");
            assert_eq!(buffer.pending(), "data: third\r\rstill pending");
        }
    }

    #[test]
    fn incremental_buffer_compacts_without_losing_tail_or_partial_utf8() {
        let input = "data: x\n\n".repeat(20_000);
        let mut buffer = SseBuffer::new();
        buffer.push_bytes(input.as_bytes());
        for _ in 0..20_000 {
            assert_eq!(buffer.next_block().as_deref(), Some("data: x"));
        }
        assert_eq!(buffer.next_block(), None);
        buffer.push_bytes(&"界".as_bytes()[..2]);
        assert_eq!(buffer.pending_len(), 0);
        assert_eq!(buffer.utf8_remainder_len(), 2);
        buffer.push_bytes(&"界".as_bytes()[2..]);
        assert_eq!(buffer.finish_pending(), "界");
    }

    #[test]
    fn incremental_buffer_resumes_after_large_fragmented_event() {
        let mut buffer = SseBuffer::new();
        for _ in 0..1000 {
            buffer.push_bytes(b"abcd");
            assert_eq!(buffer.next_block(), None);
        }
        buffer.push_bytes(b"\r\n\r");
        assert_eq!(buffer.next_block(), None);
        buffer.push_bytes(b"\nrest");
        assert_eq!(buffer.next_block(), Some("abcd".repeat(1000)));
        assert_eq!(buffer.pending(), "rest");
    }

    #[test]
    fn strip_sse_field_accepts_optional_space() {
        assert_eq!(
            strip_sse_field("data: {\"ok\":true}", "data"),
            Some("{\"ok\":true}")
        );
        assert_eq!(
            strip_sse_field("data:{\"ok\":true}", "data"),
            Some("{\"ok\":true}")
        );
        assert_eq!(strip_sse_field("event: done", "event"), Some("done"));
        assert_eq!(strip_sse_field("id:1", "data"), None);
    }

    #[test]
    fn take_sse_block_supports_lf_and_crlf() {
        let mut lf = "data: {\"ok\":true}\n\nrest".to_string();
        assert_eq!(
            take_sse_block(&mut lf),
            Some("data: {\"ok\":true}".to_string())
        );
        assert_eq!(lf, "rest");

        let mut crlf = "data: {\"ok\":true}\r\n\r\nrest".to_string();
        assert_eq!(
            take_sse_block(&mut crlf),
            Some("data: {\"ok\":true}".to_string())
        );
        assert_eq!(crlf, "rest");
    }

    #[test]
    fn append_utf8_safe_preserves_split_multibyte_characters() {
        let bytes = "你好".as_bytes();
        let mut buffer = String::new();
        let mut remainder = Vec::new();

        append_utf8_safe(&mut buffer, &mut remainder, &bytes[..2]);
        assert_eq!(buffer, "");
        assert_eq!(remainder, bytes[..2]);

        append_utf8_safe(&mut buffer, &mut remainder, &bytes[2..]);
        assert_eq!(buffer, "你好");
        assert!(remainder.is_empty());
    }
}
