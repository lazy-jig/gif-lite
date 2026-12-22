pub mod gif_io;
pub mod image_io;
pub mod video_io;

use anyhow::{Result, ensure};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub struct Progress {
    pub cancel: Arc<AtomicBool>,
    pub status: Mutex<(&'static str, usize, usize)>,
}
impl Progress {
    pub fn check(&self) -> Result<()> {
        ensure!(!self.cancel.load(Ordering::Relaxed), "已取消");
        Ok(())
    }
    pub fn report(&self, stage: &'static str, i: usize, n: usize) -> Result<()> {
        self.check()?;
        *self.status.lock().unwrap() = (stage, i, n);
        Ok(())
    }
}

// Keep a single oversized input from exhausting the desktop process.
pub fn check_size([w, h]: [u32; 2], frames: usize) -> Result<()> {
    ensure!(
        w > 0 && h > 0 && w <= 65535 && h <= 65535,
        "画布宽高需在 1 到 65535 像素之间"
    );
    let pixels = u64::from(w) * u64::from(h);
    ensure!(
        pixels <= 48_000_000 && pixels.saturating_mul(frames as u64) <= 536_870_912,
        "画面或帧数过大，请降低分辨率或减少帧数（单帧最多 4800 万像素，项目最多 2 GiB 像素数据）"
    );
    Ok(())
}
