use crate::document::ProductDocument;
use std::time::Duration;
use tokio::sync::mpsc::Sender;
use tokio::time::Instant;

pub struct Batcher {
    cap: usize,
    interval: Duration,
    last_flush: Instant,
    buf: Vec<ProductDocument>,
    out: Sender<Vec<ProductDocument>>,
}

impl Batcher {
    pub fn new(cap: usize, interval: Duration, out: Sender<Vec<ProductDocument>>) -> Self {
        Self {
            cap,
            interval,
            last_flush: Instant::now(),
            buf: Vec::with_capacity(cap),
            out,
        }
    }

    pub async fn push(&mut self, doc: ProductDocument) {
        self.buf.push(doc);
        if self.buf.len() >= self.cap {
            self.flush().await;
        } else {
            let elapsed = self.last_flush.elapsed();
            if elapsed >= self.interval {
                self.flush().await;
            } else {
                let remaining = self.interval - elapsed;
                let out = self.out.clone();
                let drained: Vec<_> = std::mem::take(&mut self.buf);
                if !drained.is_empty() {
                    tokio::spawn(async move {
                        tokio::time::sleep(remaining).await;
                        let _ = out.send(drained).await;
                    });
                }
                self.last_flush = Instant::now();
            }
        }
    }

    pub async fn flush(&mut self) {
        if self.buf.is_empty() {
            return;
        }
        let batch = std::mem::take(&mut self.buf);
        let _ = self.out.send(batch).await;
        self.last_flush = Instant::now();
    }
}
