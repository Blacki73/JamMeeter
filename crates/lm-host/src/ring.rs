//! Single-producer / single-consumer byte ring for whole messages, RT-safe on
//! both ends (no allocation, no locks). Carries atom messages between a
//! plugin (RT thread) and its window (UI thread).
//!
//! A message is `[port: u32][len: u32][len bytes]`. A writer that does not
//! find room for the whole message drops it (the caller decides whether that
//! matters; LSP resends its graphs anyway).

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicUsize, Ordering};

const HEADER: usize = 8;

pub struct ByteRing {
    buf: Box<[UnsafeCell<u8>]>,
    mask: usize,
    /// Total bytes written / read (monotonic; positions are `& mask`).
    head: AtomicUsize,
    tail: AtomicUsize,
}

// SAFETY: one writer and one reader at a time (documented contract); the
// head/tail handshake (Release/Acquire) orders the byte copies.
unsafe impl Sync for ByteRing {}
unsafe impl Send for ByteRing {}

impl ByteRing {
    /// A ring of at least `capacity` bytes (rounded up to a power of two).
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(64).next_power_of_two();
        Self {
            buf: (0..cap).map(|_| UnsafeCell::new(0)).collect(),
            mask: cap - 1,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    fn base(&self) -> *mut u8 {
        // UnsafeCell<u8> has the layout of u8.
        self.buf.as_ptr() as *mut u8
    }

    /// Copy in at ring position `at`, in at most two pieces (wrap-around).
    fn copy_in(&self, at: usize, src: &[u8]) {
        let start = at & self.mask;
        let first = src.len().min(self.buf.len() - start);
        // SAFETY: both pieces lie inside the buffer; the region is free
        // (checked by the writer against `tail`).
        unsafe {
            std::ptr::copy_nonoverlapping(src.as_ptr(), self.base().add(start), first);
            std::ptr::copy_nonoverlapping(src.as_ptr().add(first), self.base(), src.len() - first);
        }
    }

    fn copy_out(&self, at: usize, dst: &mut [u8]) {
        let start = at & self.mask;
        let first = dst.len().min(self.buf.len() - start);
        // SAFETY: as in `copy_in`; the region was published by `head`.
        unsafe {
            std::ptr::copy_nonoverlapping(self.base().add(start), dst.as_mut_ptr(), first);
            std::ptr::copy_nonoverlapping(self.base(), dst.as_mut_ptr().add(first), dst.len() - first);
        }
    }

    /// Writer: append one message made of `parts` for `port`. False (and
    /// nothing written) when it does not fit.
    pub fn write(&self, port: u32, parts: &[&[u8]]) -> bool {
        let len: usize = parts.iter().map(|p| p.len()).sum();
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        if self.buf.len() - (head - tail) < HEADER + len {
            return false;
        }
        self.copy_in(head, &port.to_ne_bytes());
        self.copy_in(head + 4, &(len as u32).to_ne_bytes());
        let mut at = head + HEADER;
        for p in parts {
            self.copy_in(at, p);
            at += p.len();
        }
        self.head.store(at, Ordering::Release);
        true
    }

    /// Reader: next message into `dst`; returns `(port, len)`. A message
    /// longer than `dst` is skipped (and the next one returned).
    pub fn read(&self, dst: &mut [u8]) -> Option<(u32, usize)> {
        loop {
            let tail = self.tail.load(Ordering::Relaxed);
            let head = self.head.load(Ordering::Acquire);
            if head - tail < HEADER {
                return None;
            }
            let mut h = [0u8; HEADER];
            self.copy_out(tail, &mut h);
            let port = u32::from_ne_bytes([h[0], h[1], h[2], h[3]]);
            let len = u32::from_ne_bytes([h[4], h[5], h[6], h[7]]) as usize;
            let fits = len <= dst.len();
            if fits {
                self.copy_out(tail + HEADER, &mut dst[..len]);
            }
            self.tail.store(tail + HEADER + len, Ordering::Release);
            if fits {
                return Some((port, len));
            }
        }
    }

    /// Reader: drop everything queued.
    pub fn clear(&self) {
        self.tail.store(self.head.load(Ordering::Acquire), Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_come_out_whole_and_in_order_across_the_wrap() {
        let r = ByteRing::new(64);
        let mut dst = [0u8; 64];
        for round in 0..50u32 {
            let a = [round as u8; 10];
            let b = [0xAB; 7];
            assert!(r.write(round, &[&a, &b]));
            assert!(r.write(round + 1000, &[&[1, 2, 3]]));
            assert_eq!(r.read(&mut dst), Some((round, 17)));
            assert_eq!(&dst[..10], &a);
            assert_eq!(&dst[10..17], &b);
            assert_eq!(r.read(&mut dst), Some((round + 1000, 3)));
            assert_eq!(r.read(&mut dst), None);
        }
    }

    #[test]
    fn a_full_ring_drops_the_new_message_only() {
        let r = ByteRing::new(64);
        assert!(r.write(1, &[&[0; 40]]));
        assert!(!r.write(2, &[&[0; 40]]), "48 + 48 > 64");
        let mut dst = [0u8; 64];
        assert_eq!(r.read(&mut dst), Some((1, 40)));
        assert!(r.write(2, &[&[0; 40]]));
    }

    #[test]
    fn too_long_messages_are_skipped_by_the_reader() {
        let r = ByteRing::new(256);
        r.write(1, &[&[0; 100]]);
        r.write(2, &[&[5; 4]]);
        let mut small = [0u8; 16];
        assert_eq!(r.read(&mut small), Some((2, 4)));
        r.write(3, &[&[0; 4]]);
        r.clear();
        assert_eq!(r.read(&mut small), None);
    }

    #[test]
    fn two_threads() {
        let r = std::sync::Arc::new(ByteRing::new(1024));
        let w = r.clone();
        let t = std::thread::spawn(move || {
            let mut i = 0u32;
            while i < 20_000 {
                let payload = i.to_ne_bytes();
                if w.write(i, &[&payload, &payload]) {
                    i += 1;
                }
            }
        });
        let mut dst = [0u8; 8];
        let mut next = 0u32;
        while next < 20_000 {
            if let Some((port, 8)) = r.read(&mut dst) {
                assert_eq!(port, next);
                assert_eq!(dst[..4], next.to_ne_bytes());
                assert_eq!(dst[4..], next.to_ne_bytes());
                next += 1;
            }
        }
        t.join().unwrap();
    }
}
