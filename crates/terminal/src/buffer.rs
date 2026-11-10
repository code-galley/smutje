// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bounded ring buffer for raw terminal output.

use std::collections::VecDeque;

/// Default ring buffer capacity (1 MiB).
pub const DEFAULT_CAPACITY: usize = 1024 * 1024;

/// A drop-oldest byte buffer that tracks the absolute stream offset.
///
/// Offsets count every byte ever pushed, not just the bytes currently
/// retained, so a controller that reconnects can ask for everything after the
/// last byte it saw. Bytes that have already fallen out of the ring are
/// skipped instead of causing an error.
#[derive(Debug, Clone)]
pub struct TerminalBuffer {
    capacity: usize,
    bytes: VecDeque<u8>,
    total: u64,
}

impl TerminalBuffer {
    /// Creates a buffer retaining at most `capacity` bytes.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            bytes: VecDeque::new(),
            total: 0,
        }
    }

    /// Retained capacity in bytes.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Absolute offset of the next byte that will be pushed.
    ///
    /// This is also the total number of bytes ever pushed, including bytes
    /// already dropped from the ring.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.total
    }

    /// Returns `true` when no bytes have ever been pushed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }

    /// Appends bytes, dropping the oldest retained bytes when over capacity.
    pub fn push(&mut self, bytes: &[u8]) {
        self.total = self.total.saturating_add(bytes.len() as u64);
        self.bytes.extend(bytes.iter().copied());

        if self.bytes.len() > self.capacity {
            let excess = self.bytes.len() - self.capacity;
            self.bytes.drain(..excess);
        }
    }

    /// Returns the current end offset and the bytes after `offset`.
    ///
    /// The returned offset can be passed to [`Self::snapshot_from`] on the
    /// next reconnect. An offset inside the dropped region resumes at the
    /// oldest retained byte; an offset at or beyond the end yields no data.
    #[must_use]
    pub fn snapshot_from(&self, offset: u64) -> (u64, Vec<u8>) {
        let end = self.total;
        if offset >= end {
            return (end, Vec::new());
        }

        let start = self.start_offset();
        let from = offset.max(start);
        let skip = usize::try_from(from - start).unwrap_or(usize::MAX);
        (end, self.bytes.iter().skip(skip).copied().collect())
    }

    fn start_offset(&self) -> u64 {
        self.total.saturating_sub(self.bytes.len() as u64)
    }
}

impl Default for TerminalBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_CAPACITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumes_from_offset_after_wrap() {
        let mut buffer = TerminalBuffer::new(8);
        buffer.push(b"abcdefghij");
        assert_eq!(buffer.len(), 10);

        let (end, data) = buffer.snapshot_from(0);
        assert_eq!(end, 10);
        assert_eq!(data, b"cdefghij");

        let (end, data) = buffer.snapshot_from(5);
        assert_eq!(end, 10);
        assert_eq!(data, b"fghij");

        let (end, data) = buffer.snapshot_from(10);
        assert_eq!(end, 10);
        assert!(data.is_empty());
    }

    #[test]
    fn clamps_offsets_beyond_the_end() {
        let mut buffer = TerminalBuffer::new(16);
        buffer.push(b"hello");
        let (end, data) = buffer.snapshot_from(99);
        assert_eq!(end, 5);
        assert!(data.is_empty());
    }

    #[test]
    fn large_push_keeps_only_the_tail() {
        let mut buffer = TerminalBuffer::new(4);
        buffer.push(b"0123456789");
        let (end, data) = buffer.snapshot_from(0);
        assert_eq!(end, 10);
        assert_eq!(data, b"6789");
    }

    #[test]
    fn zero_capacity_retains_nothing() {
        let mut buffer = TerminalBuffer::new(0);
        buffer.push(b"abc");
        assert_eq!(buffer.len(), 3);
        let (end, data) = buffer.snapshot_from(0);
        assert_eq!(end, 3);
        assert!(data.is_empty());
    }
}
