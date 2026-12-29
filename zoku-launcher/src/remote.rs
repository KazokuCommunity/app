//! Membaca sebagian berkas lewat HTTP Range, supaya hanya isi ZIP yang perlu diunduh.
use crate::lang::t;
use anyhow::Result;
use futures_lite::io::{AsyncBufRead, AsyncRead, AsyncSeek};
use std::{
    io::{self, Read, SeekFrom},
    pin::Pin,
    sync::atomic::{AtomicBool, Ordering},
    task::{Context, Poll},
    time::Duration,
};

type Body = Box<dyn Read + Send>;

/// Potongan untuk membaca daftar isi, sekaligus jarak yang lebih murah dilewati
/// daripada membuka permintaan baru.
const BLOCK: u64 = 256 << 10;

pub struct Remote<'a> {
    /// Membuka isi dari posisi awal sampai sebelum posisi akhir.
    open: Box<dyn Fn(u64, u64) -> Result<Body> + 'a>,
    /// Dipanggil dengan jumlah byte yang sudah diterima sejak `plan`.
    progress: Box<dyn Fn(u64) + 'a>,
    stop: &'a AtomicBool,
    size: u64,
    pos: u64,
    plan: Vec<(u64, u64)>,
    buf: Vec<u8>,
    start: u64,
    body: Option<(Body, u64, u64)>,
    received: u64,
}

impl<'a> Remote<'a> {
    pub fn new(
        size: u64,
        stop: &'a AtomicBool,
        open: impl Fn(u64, u64) -> Result<Body> + 'a,
        progress: impl Fn(u64) + 'a,
    ) -> Self {
        Self {
            open: Box::new(open),
            progress: Box::new(progress),
            stop,
            size,
            pos: 0,
            plan: Vec::new(),
            buf: Vec::new(),
            start: 0,
            body: None,
            received: 0,
        }
    }
    /// Menetapkan bagian yang akan dibaca; yang berdekatan diambil sekaligus.
    /// Mengembalikan jumlah byte yang akan diunduh.
    pub fn plan(&mut self, mut ranges: Vec<(u64, u64)>) -> u64 {
        ranges.sort_unstable();
        self.plan.clear();
        for (from, to) in ranges {
            match self.plan.last_mut() {
                Some(last) if from <= last.1 + BLOCK => last.1 = last.1.max(to),
                _ => self.plan.push((from, to)),
            }
        }
        self.body = None;
        self.received = 0;
        self.plan.iter().map(|(from, to)| to - from).sum()
    }
    fn available(&self) -> &[u8] {
        self.pos
            .checked_sub(self.start)
            .and_then(|skip| self.buf.get(skip as usize..))
            .unwrap_or_default()
    }
    fn range(&self) -> (u64, u64) {
        self.plan
            .iter()
            .find(|(from, to)| (*from..*to).contains(&self.pos))
            .map(|(_, to)| (self.pos, *to))
            .unwrap_or_else(|| {
                let from = self.pos / BLOCK * BLOCK;
                (from, (from + BLOCK).min(self.size))
            })
    }
    fn step(&mut self) -> io::Result<()> {
        self.buf.clear();
        let usable = self.body.as_ref().is_some_and(|(_, at, end)| {
            *at <= self.pos && self.pos < *end && self.pos - at <= BLOCK
        });
        if !usable {
            let (from, to) = self.range();
            self.body = Some(((self.open)(from, to).map_err(io::Error::other)?, from, to));
        }
        let Some((body, at, end)) = &mut self.body else {
            return Err(io::ErrorKind::NotConnected.into());
        };
        let mut chunk = vec![0; (*end - *at).min(64 << 10) as usize];
        let n = body.read(&mut chunk)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        chunk.truncate(n);
        self.start = *at;
        *at += n as u64;
        self.buf = chunk;
        self.received += n as u64;
        (self.progress)(self.received);
        Ok(())
    }
    /// Mengisi penyangga di posisi sekarang. Sambungan yang putus dibuka lagi dari
    /// posisi terakhir.
    fn fill(&mut self) -> io::Result<()> {
        let mut failures = 0;
        while self.pos < self.size && self.available().is_empty() {
            if self.stop.load(Ordering::Relaxed) {
                return Err(io::Error::other(t("Stopped", "Dihentikan")));
            }
            if let Err(error) = self.step() {
                self.body = None;
                failures += 1;
                if failures > 4 {
                    return Err(error);
                }
                std::thread::sleep(if cfg!(test) {
                    Duration::from_millis(1)
                } else {
                    Duration::from_secs(failures)
                });
            }
        }
        Ok(())
    }
}

impl AsyncRead for Remote<'_> {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        out: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let mut done = 0;
        while done < out.len() {
            if let Err(error) = this.fill() {
                return Poll::Ready(if done > 0 { Ok(done) } else { Err(error) });
            }
            let ready = this.available();
            let n = ready.len().min(out.len() - done);
            if n == 0 {
                break;
            }
            out[done..done + n].copy_from_slice(&ready[..n]);
            done += n;
            this.pos += n as u64;
            // Di luar daftar isi, byte berikutnya belum tentu perlu diunduh.
            if !this.plan.is_empty() {
                break;
            }
        }
        Poll::Ready(Ok(done))
    }
}
impl AsyncBufRead for Remote<'_> {
    fn poll_fill_buf(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<&[u8]>> {
        let this = self.get_mut();
        Poll::Ready(this.fill().map(|()| this.available()))
    }
    fn consume(self: Pin<&mut Self>, amount: usize) {
        self.get_mut().pos += amount as u64;
    }
}
impl AsyncSeek for Remote<'_> {
    fn poll_seek(self: Pin<&mut Self>, _: &mut Context<'_>, to: SeekFrom) -> Poll<io::Result<u64>> {
        let this = self.get_mut();
        let target = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => this.size.checked_add_signed(by),
            SeekFrom::Current(by) => this.pos.checked_add_signed(by),
        };
        Poll::Ready(match target {
            Some(at) => {
                this.pos = at;
                Ok(at)
            }
            None => Err(io::ErrorKind::InvalidInput.into()),
        })
    }
}
