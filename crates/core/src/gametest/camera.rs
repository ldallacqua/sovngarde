//! Pictures of the game's window while a test runs. Windows draws the window for us, so another window may have the
//! focus or cover it, and no key reaches the game. Each picture gets a quick look for what no place should show.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use crate::launch;
use crate::workspace::Layout;

/// How the pictures' file names start.
pub const PREFIX: &str = "window-";
/// Between two pictures. A game that loads answers late, and the next picture waits for it.
const EVERY: Duration = Duration::from_millis(500);
/// Pictures are made at most this wide: enough to see a seam or a hole.
const WIDTH: usize = 1920;
const QUALITY: u8 = 85;
/// Average brightness (0 to 255) under which a picture counts as black. A dungeon at night is around 8.
const BLACK: f32 = 2.0;
/// Share of the picture, in percent, that must have the missing texture's purple.
const PURPLE: f32 = 0.3;

/// A window's pixels: blue, green, red and an unused byte each, from the top row down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub bgra: Vec<u8>,
}

/// What looks wrong in a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Oddity {
    /// Nothing to see.
    Black,
    /// The purple Skyrim draws where a texture is missing.
    Purple,
}

/// One picture, saved.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// When it was asked for.
    pub at: SystemTime,
    pub file: String,
    pub oddity: Option<Oddity>,
}

/// Takes pictures on a thread of its own until [`Camera::stop`]: a window that doesn't answer holds a picture for
/// seconds, and the test goes on watching the game meanwhile.
pub struct Camera {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Vec<Frame>>,
}

impl Camera {
    /// Pictures go to `dir`, named by the time from `clock`.
    pub fn start(layout: &Layout, dir: &Path, clock: Instant) -> Camera {
        let stop = Arc::new(AtomicBool::new(false));
        let (layout, dir, stopped) = (layout.clone(), dir.to_owned(), stop.clone());
        let thread = std::thread::spawn(move || {
            let mut frames = Vec::new();
            let mut last: Option<Pixels> = None;
            while !stopped.load(Ordering::Relaxed) {
                let (at, began) = (SystemTime::now(), Instant::now());
                // A game that hangs gives the same picture again and again: one is enough.
                if let Some(pixels) = launch::game_picture(&layout).map(|p| shrink(&p, WIDTH))
                    && last.as_ref() != Some(&pixels)
                {
                    let file = format!("{PREFIX}{:07.1}.jpg", clock.elapsed().as_secs_f32());
                    if save(&dir.join(&file), &pixels) {
                        frames.push(Frame { at, file, oddity: oddity(&pixels) });
                    }
                    last = Some(pixels);
                }
                std::thread::sleep(EVERY.saturating_sub(began.elapsed()).max(Duration::from_millis(50)));
            }
            frames
        });
        Camera { stop, thread }
    }

    pub fn stop(self) -> Vec<Frame> {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.join().unwrap_or_default()
    }
}

/// Of `frames`, the ones that show a stop: `count` of them, spread over the time from `from` to `to`, oldest first.
pub fn pick(frames: &[Frame], from: SystemTime, to: SystemTime, count: usize) -> Vec<Frame> {
    let inside: Vec<&Frame> = frames.iter().filter(|f| f.at >= from && f.at < to).collect();
    if inside.len() <= count {
        return inside.into_iter().cloned().collect();
    }
    let step = |i: usize| if count == 1 { inside.len() - 1 } else { i * (inside.len() - 1) / (count - 1) };
    (0..count).map(|i| inside[step(i)].clone()).collect()
}

/// Delete the pictures of `frames` that aren't in `kept`.
pub fn discard(dir: &Path, frames: &[Frame], kept: &[String]) {
    let extra: Vec<PathBuf> = frames.iter().filter(|f| !kept.contains(&f.file)).map(|f| dir.join(&f.file)).collect();
    for path in extra {
        let _ = std::fs::remove_file(path);
    }
}

/// The picture at a whole fraction of its size, at most `width` wide. Each new pixel is the average of a block.
fn shrink(from: &Pixels, width: usize) -> Pixels {
    let by = from.width.div_ceil(width).max(1);
    let (w, h) = (from.width / by, from.height / by);
    let mut bgra = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 3];
            for row in 0..by {
                let start = ((y * by + row) * from.width + x * by) * 4;
                for pixel in from.bgra[start..start + by * 4].as_chunks::<4>().0 {
                    for (total, value) in sum.iter_mut().zip(pixel) {
                        *total += u32::from(*value);
                    }
                }
            }
            bgra.extend(sum.map(|total| (total / (by * by) as u32) as u8));
            bgra.push(255);
        }
    }
    Pixels { width: w, height: h, bgra }
}

fn save(path: &Path, pixels: &Pixels) -> bool {
    let (Ok(width), Ok(height)) = (u16::try_from(pixels.width), u16::try_from(pixels.height)) else { return false };
    jpeg_encoder::Encoder::new_file(path, QUALITY)
        .and_then(|encoder| encoder.encode(&pixels.bgra, width, height, jpeg_encoder::ColorType::Bgra))
        .is_ok()
}

fn oddity(pixels: &Pixels) -> Option<Oddity> {
    let count = (pixels.bgra.len() / 4).max(1) as f32;
    let (mut light, mut purple) = (0u64, 0u32);
    for pixel in pixels.bgra.as_chunks::<4>().0 {
        let (b, g, r) = (u32::from(pixel[0]), u32::from(pixel[1]), u32::from(pixel[2]));
        light += u64::from((r + g + b) / 3);
        // Red and blue alike, and next to no green: no flower or sky comes close.
        if r.min(b) > 100 && g * 4 < r.min(b) && r.abs_diff(b) * 3 < r.max(b) {
            purple += 1;
        }
    }
    if light as f32 / count < BLACK {
        Some(Oddity::Black)
    } else if purple as f32 * 100.0 / count > PURPLE {
        Some(Oddity::Purple)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(width: usize, height: usize, bgr: [u8; 3]) -> Pixels {
        let pixel = [bgr[0], bgr[1], bgr[2], 255];
        Pixels { width, height, bgra: pixel.repeat(width * height) }
    }

    #[test]
    fn shrinks_by_whole_blocks() {
        let mut big = filled(8, 4, [0, 0, 0]);
        // The first block of two by two: one white pixel of four.
        big.bgra[..3].fill(255);
        let small = shrink(&big, 4);
        assert_eq!((small.width, small.height, small.bgra.len()), (4, 2, 32));
        assert_eq!(small.bgra[..8], [63, 63, 63, 255, 0, 0, 0, 255]);
        assert_eq!(shrink(&big, 1920), big);
    }

    #[test]
    fn sees_black_and_missing_textures() {
        assert_eq!(oddity(&filled(10, 10, [1, 1, 1])), Some(Oddity::Black));
        assert_eq!(oddity(&filled(10, 10, [90, 120, 100])), None);
        let mut hole = filled(100, 10, [90, 120, 100]);
        for pixel in hole.bgra.as_chunks_mut::<4>().0.iter_mut().take(10) {
            pixel.copy_from_slice(&[230, 10, 240, 255]);
        }
        assert_eq!(oddity(&hole), Some(Oddity::Purple));
        // Mountain flowers and a dusk sky.
        assert_eq!(oddity(&filled(10, 10, [180, 90, 150])), None);
    }

    #[test]
    fn picks_pictures_spread_over_a_stop() {
        let start = SystemTime::now();
        let at = |secs| start + Duration::from_secs(secs);
        let frames: Vec<Frame> = (0..10).map(|i| Frame { at: at(i), file: format!("{i}.jpg"), oddity: None }).collect();
        let names = |got: Vec<Frame>| got.into_iter().map(|f| f.file).collect::<Vec<_>>();
        assert_eq!(names(pick(&frames, at(2), at(9), 3)), ["2.jpg", "5.jpg", "8.jpg"]);
        assert_eq!(names(pick(&frames, at(2), at(9), 1)), ["8.jpg"]);
        assert_eq!(names(pick(&frames, at(8), at(20), 3)), ["8.jpg", "9.jpg"]);
        assert!(pick(&frames, at(20), at(30), 3).is_empty());
    }

    #[test]
    fn saves_a_jpeg_and_discards_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.jpg", "b.jpg"] {
            assert!(save(&dir.path().join(name), &filled(16, 16, [10, 20, 30])));
        }
        assert_eq!(std::fs::read(dir.path().join("a.jpg")).unwrap()[..2], [0xFF, 0xD8]);
        let frame = |file: &str| Frame { at: SystemTime::now(), file: file.into(), oddity: None };
        discard(dir.path(), &[frame("a.jpg"), frame("b.jpg")], &["b.jpg".into()]);
        assert!(!dir.path().join("a.jpg").exists() && dir.path().join("b.jpg").exists());
    }
}
