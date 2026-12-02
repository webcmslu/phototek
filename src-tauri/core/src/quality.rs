//! How good a photo looks, for choosing the best moments of a trip or a day
//! when nobody has marked favourites yet (a card just copied off a camera).
//!
//! - **Sharpness and exposure** are measured at each scan on the photo's
//!   preview (its grid thumbnail when the preview was trimmed away), and kept
//!   in the `quality` table.
//! - **Aesthetics** come from the photo's CLIP point (search by content,
//!   clip.rs), through LAION's aesthetic predictor: one linear layer, 512
//!   weights and a bias (`data/aesthetic_vit_b32.bin`, MIT). About 1 to 10;
//!   most photos land between 4 and 6.5.
//!
//! Sharpness is how strong the edges are in the sharpest twentieth of the
//! picture, so a portrait with a soft background still counts as sharp; it
//! means something only next to the photos of the same trip or day.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use image::imageops::{self, FilterType};
use image::RgbImage;
use rayon::prelude::*;
use rusqlite::{params, Connection, TransactionBehavior};

use crate::indexer::{Phase, Progress};
use crate::thumbs::{ThumbCache, ThumbSize};

/// Pictures are measured at this long side (or smaller, never enlarged).
const SIDE: u32 = 768;
/// The picture is cut into this many tiles across and down.
const TILES: u32 = 12;
/// The share of tiles, sharpest first, that make the sharpness: enough to
/// ignore a speck of noise, few enough for a small subject.
const SHARPEST_SHARE: f32 = 0.05;
/// Grey levels (0-255) below and above which a pixel is crushed or burnt.
const CRUSHED: u8 = 8;
const BURNT: u8 = 247;

const WRITE_BATCH: usize = 500;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(200);

/// What was measured on a picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    /// Edge strength in the sharpest twentieth of the picture.
    pub sharpness: f32,
    /// Mean grey level, 0 to 1.
    pub brightness: f32,
    /// Share of the pixels that are black.
    pub crushed: f32,
    /// Share of the pixels that are white.
    pub burnt: f32,
    /// The long side it was measured at: a grid thumbnail's measures are
    /// not those of a preview.
    pub side: u32,
}

/// Measures a picture (a preview or a grid thumbnail).
pub fn measure(picture: &RgbImage) -> Measure {
    let grey = imageops::grayscale(picture);
    let (width, height) = grey.dimensions();
    let long = width.max(height);
    let grey = if long > SIDE {
        let scale = SIDE as f32 / long as f32;
        imageops::resize(
            &grey,
            ((width as f32 * scale).round() as u32).max(1),
            ((height as f32 * scale).round() as u32).max(1),
            FilterType::Triangle,
        )
    } else {
        grey
    };
    let (width, height) = grey.dimensions();
    let pixels = grey.as_raw();
    let at = |x: u32, y: u32| f32::from(pixels[(y * width + x) as usize]);

    let total = (width * height).max(1) as f32;
    let mut sum = 0u64;
    let (mut crushed, mut burnt) = (0u32, 0u32);
    for &value in pixels {
        sum += u64::from(value);
        crushed += u32::from(value <= CRUSHED);
        burnt += u32::from(value >= BURNT);
    }

    // The Laplacian's strength, tile by tile.
    let mut tiles = vec![(0f32, 0u32); (TILES * TILES) as usize];
    if width >= 3 && height >= 3 {
        for y in 1..height - 1 {
            let row = (y * TILES / height) * TILES;
            for x in 1..width - 1 {
                let edge =
                    (4.0 * at(x, y) - at(x - 1, y) - at(x + 1, y) - at(x, y - 1) - at(x, y + 1))
                        .abs();
                let tile = &mut tiles[(row + x * TILES / width) as usize];
                tile.0 += edge;
                tile.1 += 1;
            }
        }
    }
    let mut strengths: Vec<f32> = tiles
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(sum, count)| sum / *count as f32)
        .collect();
    strengths.sort_by(|a, b| b.total_cmp(a));
    let sharpest = ((strengths.len() as f32 * SHARPEST_SHARE).ceil() as usize).max(1);
    let sharpness = if strengths.is_empty() {
        0.0
    } else {
        strengths[..sharpest.min(strengths.len())]
            .iter()
            .sum::<f32>()
            / sharpest as f32
    };

    Measure {
        sharpness,
        brightness: sum as f32 / total / 255.0,
        crushed: crushed as f32 / total,
        burnt: burnt as f32 / total,
        side: width.max(height),
    }
}

const AESTHETIC: &[u8] = include_bytes!("../data/aesthetic_vit_b32.bin");

/// How good a photo looks, about 1 to 10, from its CLIP point (length 1).
/// `None` for a point of another length (an empty one: no thumbnail).
pub fn aesthetic(point: &[f32]) -> Option<f32> {
    if point.len() != crate::clip::DIMENSIONS {
        return None;
    }
    let value = |i: usize| f32::from_le_bytes(AESTHETIC[i * 4..i * 4 + 4].try_into().unwrap());
    let bias = value(crate::clip::DIMENSIONS);
    Some(
        point
            .iter()
            .enumerate()
            .map(|(i, x)| x * value(i))
            .sum::<f32>()
            + bias,
    )
}

/// Bits in a sketch: enough to tell two points' similarity to about ±0.02
/// where it matters (0.85 to 0.95), in 64 bytes instead of 2 KB.
pub const SKETCH_BITS: usize = 512;
pub type Sketch = [u64; SKETCH_BITS / 64];

/// Random directions, the same on every device (a fixed seed): a sketch
/// keeps on which side of each one a point lies.
fn directions() -> &'static [f32] {
    static DIRECTIONS: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    DIRECTIONS.get_or_init(|| {
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut uniform = move || {
            // xorshift64*, then a float in (0, 1].
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            ((state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 + 1.0) / (1u64 << 53) as f64
        };
        (0..SKETCH_BITS * crate::clip::DIMENSIONS)
            .map(|_| {
                // Box-Muller: a normal draw, so every direction is as likely.
                ((-2.0 * uniform().ln()).sqrt() * (std::f64::consts::TAU * uniform()).cos()) as f32
            })
            .collect()
    })
}

/// The sketch of a CLIP point, or `None` for a point of another length.
pub fn sketch(point: &[f32]) -> Option<Sketch> {
    if point.len() != crate::clip::DIMENSIONS {
        return None;
    }
    let mut sketch = [0u64; SKETCH_BITS / 64];
    for (bit, direction) in directions().chunks_exact(point.len()).enumerate() {
        let side: f32 = direction.iter().zip(point).map(|(d, x)| d * x).sum();
        if side > 0.0 {
            sketch[bit / 64] |= 1 << (bit % 64);
        }
    }
    Some(sketch)
}

/// About how alike two photos are, as CLIP sees them (the cosine of their
/// points): 1 for the same, 0.9 and up for the same moment.
pub fn similarity(a: &Sketch, b: &Sketch) -> f32 {
    let differ: u32 = a.iter().zip(b).map(|(x, y)| (x ^ y).count_ones()).sum();
    (std::f32::consts::PI * differ as f32 / SKETCH_BITS as f32).cos()
}

pub fn sketch_from_bytes(bytes: &[u8]) -> Option<Sketch> {
    if bytes.len() != SKETCH_BITS / 8 {
        return None;
    }
    let mut sketch = [0u64; SKETCH_BITS / 64];
    for (word, chunk) in sketch.iter_mut().zip(bytes.as_chunks::<8>().0) {
        *word = u64::from_le_bytes(*chunk);
    }
    Some(sketch)
}

fn sketch_bytes(sketch: &Sketch) -> Vec<u8> {
    sketch.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// Works out the aesthetic score and sketch of the photos whose CLIP point
/// has none yet (new points, or all of them once). Returns how many.
pub fn look_pending(conn: &mut Connection) -> rusqlite::Result<usize> {
    let pending: Vec<(String, Vec<u8>)> = conn
        .prepare(
            "SELECT fingerprint, point FROM content.embedding
             WHERE fingerprint NOT IN (SELECT fingerprint FROM content.look)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    // A photo's aesthetic score and sketch, as stored.
    type Look<'a> = (&'a String, Option<f32>, Option<Vec<u8>>);
    let looks: Vec<Look> = pending
        .par_iter()
        .map(|(fingerprint, bytes)| {
            let point: Vec<f32> = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            (
                fingerprint,
                aesthetic(&point),
                sketch(&point).map(|s| sketch_bytes(&s)),
            )
        })
        .collect();
    for chunk in looks.chunks(WRITE_BATCH) {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        {
            let mut insert = tx.prepare(
                "INSERT OR REPLACE INTO content.look (fingerprint, aesthetic, sketch)
                 VALUES (?1, ?2, ?3)",
            )?;
            for (fingerprint, aesthetic, sketch) in chunk {
                insert.execute(params![fingerprint, aesthetic, sketch])?;
            }
        }
        tx.commit()?;
    }
    Ok(looks.len())
}

/// Measures the photos that have thumbnails but no measures yet. Returns
/// how many were measured.
pub fn measure_pending(
    conn: &mut Connection,
    cache: &ThumbCache,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(Progress) + Sync),
) -> rusqlite::Result<usize> {
    let pending: Vec<String> = conn
        .prepare(
            "SELECT DISTINCT fingerprint FROM photos
             WHERE kind = 0 AND thumb_state = 1 AND part = 0
               AND fingerprint NOT IN (SELECT fingerprint FROM quality)",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let total = pending.len() as u64;
    if total == 0 {
        return Ok(0);
    }
    let report = |done| {
        on_progress(Progress {
            phase: Phase::Comparing,
            discovered: 0,
            total,
            done,
            known: 0,
        })
    };
    report(0);

    let mut done = 0u64;
    let mut last_progress = Instant::now();
    std::thread::scope(|scope| -> rusqlite::Result<()> {
        let (sender, receiver) = mpsc::sync_channel::<(&String, Option<Measure>)>(WRITE_BATCH);
        let pending = &pending;
        scope.spawn(move || {
            pending
                .par_iter()
                .for_each_with(sender, |sender, fingerprint| {
                    if cancel.load(Ordering::Relaxed) {
                        return;
                    }
                    let preview = cache.path(ThumbSize::Preview, fingerprint);
                    let file = if preview.is_file() {
                        preview
                    } else {
                        cache.path(ThumbSize::Grid, fingerprint)
                    };
                    let measured = image::open(file)
                        .ok()
                        .map(|picture| measure(&picture.into_rgb8()));
                    let _ = sender.send((fingerprint, measured));
                });
        });

        let mut batch: Vec<(&String, Measure)> = Vec::with_capacity(WRITE_BATCH);
        let mut write = |batch: &mut Vec<(&String, Measure)>| -> rusqlite::Result<()> {
            if batch.is_empty() {
                return Ok(());
            }
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            {
                let mut insert = tx.prepare(
                    "INSERT OR REPLACE INTO quality
                     (fingerprint, sharpness, brightness, crushed, burnt, side)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )?;
                for (fingerprint, m) in batch.drain(..) {
                    insert.execute(params![
                        fingerprint,
                        m.sharpness,
                        m.brightness,
                        m.crushed,
                        m.burnt,
                        m.side
                    ])?;
                }
            }
            tx.commit()
        };
        loop {
            match receiver.recv_timeout(PROGRESS_INTERVAL) {
                Ok((fingerprint, measured)) => {
                    // A thumbnail that can't be read is tried again next time.
                    if let Some(measured) = measured {
                        batch.push((fingerprint, measured));
                    }
                    done += 1;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if batch.len() >= WRITE_BATCH {
                write(&mut batch)?;
            }
            if last_progress.elapsed() >= PROGRESS_INTERVAL {
                last_progress = Instant::now();
                report(done);
            }
        }
        write(&mut batch)
    })?;
    report(total);
    Ok(done as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    /// Black and white squares, `blur` times softened.
    fn checkerboard(blur: f32) -> RgbImage {
        let picture = RgbImage::from_fn(600, 400, |x, y| {
            if (x / 25 + y / 25) % 2 == 0 {
                Rgb([230, 230, 230])
            } else {
                Rgb([30, 30, 30])
            }
        });
        if blur > 0.0 {
            imageops::blur(&picture, blur)
        } else {
            picture
        }
    }

    #[test]
    fn a_blurred_picture_is_less_sharp() {
        let sharp = measure(&checkerboard(0.0)).sharpness;
        let soft = measure(&checkerboard(3.0)).sharpness;
        assert!(sharp > 3.0 * soft, "sharp {sharp}, soft {soft}");
    }

    #[test]
    fn a_sharp_subject_on_a_soft_background_is_sharp() {
        let mut picture = imageops::blur(&checkerboard(0.0), 4.0);
        let subject = checkerboard(0.0);
        for y in 150..250 {
            for x in 250..350 {
                picture.put_pixel(x, y, *subject.get_pixel(x, y));
            }
        }
        let all_sharp = measure(&checkerboard(0.0)).sharpness;
        let mixed = measure(&picture).sharpness;
        assert!(
            mixed > 0.5 * all_sharp,
            "mixed {mixed}, all sharp {all_sharp}"
        );
    }

    #[test]
    fn exposure() {
        let dark = measure(&RgbImage::from_pixel(100, 100, Rgb([2, 2, 2])));
        assert!(dark.brightness < 0.02 && dark.crushed > 0.99 && dark.burnt == 0.0);
        let white = measure(&RgbImage::from_pixel(100, 100, Rgb([255, 255, 255])));
        assert!(white.brightness > 0.99 && white.burnt > 0.99);
    }

    /// Measures a real trip and lists what its memory picks, for choosing
    /// the best moments against a real library rather than by guessing.
    /// `PHOTOTEK_BENCH_DIR` holds a copy of `index.db` (and `faces.db`,
    /// `content.db`) and stands for the app's data folder (`thumbs/`,
    /// `models/`); `PHOTOTEK_BENCH_ROOT` is the library's folder;
    /// `PHOTOTEK_BENCH_DAYS` the trip's first and last day ("2020-02-22..2020-02-29").
    /// Writes `photos.tsv` (every photo of those days, measured) and
    /// `memory.tsv` (the photos the trip's memory plays) in the bench folder.
    ///
    /// `cargo test --release -p phototek-core trip_bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn trip_bench() {
        use std::io::Write;
        use std::path::PathBuf;
        let dir = PathBuf::from(std::env::var("PHOTOTEK_BENCH_DIR").expect("PHOTOTEK_BENCH_DIR"));
        let root =
            PathBuf::from(std::env::var("PHOTOTEK_BENCH_ROOT").expect("PHOTOTEK_BENCH_ROOT"));
        let days = std::env::var("PHOTOTEK_BENCH_DAYS").expect("PHOTOTEK_BENCH_DAYS");
        let day_of = |text: &str| {
            let date = chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
            (date - chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap()).num_days()
        };
        let (first, last) = days.split_once("..").expect("first..last");
        let (first, last) = (day_of(first), day_of(last));
        const DAY_MS: i64 = 86_400_000;

        let mut conn = crate::db::open(&dir.join("index.db")).unwrap();
        let cache = ThumbCache::new(&dir);
        let trip: Vec<(String, String, Option<u8>)> = conn
            .prepare(
                "SELECT fingerprint, rel_path, orientation FROM photos
                 WHERE kind = 0 AND part = 0 AND sort_date >= ?1 AND sort_date < ?2",
            )
            .unwrap()
            .query_map([first * DAY_MS, (last + 1) * DAY_MS], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        println!("{} photos in the trip", trip.len());
        let started = Instant::now();
        trip.par_iter()
            .for_each(|(fingerprint, rel_path, orientation)| {
                if !cache.path(ThumbSize::Preview, fingerprint).is_file() {
                    if let Err(e) = cache.generate(&root.join(rel_path), fingerprint, *orientation)
                    {
                        eprintln!("{rel_path}: {e}");
                    }
                }
            });
        println!("previews in {:?}", started.elapsed());

        let cancel = AtomicBool::new(false);
        let quiet = |_: Progress| {};
        let started = Instant::now();
        measure_pending(&mut conn, &cache, &cancel, &quiet).unwrap();
        println!("measured in {:?}", started.elapsed());
        if !crate::clip::model_present(&dir) {
            crate::clip::download_model(&dir, &|_| {}).unwrap();
        }
        let model = crate::clip::ContentModel::load(&dir).unwrap();
        let started = Instant::now();
        crate::clip::embed_pending(&mut conn, &cache, &model, &cancel, &quiet).unwrap();
        println!("embedded in {:?}", started.elapsed());

        let mut out = std::fs::File::create(dir.join("photos.tsv")).unwrap();
        writeln!(out, "fingerprint\trel_path\tsort_date\tcamera\tsharpness\tbrightness\tcrushed\tburnt\tside\taesthetic\tfaces\tvisual").unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT p.fingerprint, p.rel_path, p.sort_date, coalesce(p.camera_model, ''),
                        q.sharpness, q.brightness, q.crushed, q.burnt, q.side, e.point,
                        (SELECT count(*) FROM faces.face f WHERE f.fingerprint = p.fingerprint),
                        v.hash
                 FROM photos p
                 LEFT JOIN quality q ON q.fingerprint = p.fingerprint
                 LEFT JOIN content.embedding e ON e.fingerprint = p.fingerprint
                 LEFT JOIN visual v ON v.fingerprint = p.fingerprint
                 WHERE p.kind = 0 AND p.part = 0 AND p.sort_date >= ?1 AND p.sort_date < ?2
                 ORDER BY p.sort_date, p.rel_path",
            )
            .unwrap();
        let rows = stmt
            .query_map([first * DAY_MS, (last + 1) * DAY_MS], |row| {
                let point: Option<Vec<u8>> = row.get(9)?;
                let point: Vec<f32> = point
                    .unwrap_or_default()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| f32::from_le_bytes(*b))
                    .collect();
                Ok(format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<f64>>(4)?.unwrap_or(-1.0),
                    row.get::<_, Option<f64>>(5)?.unwrap_or(-1.0),
                    row.get::<_, Option<f64>>(6)?.unwrap_or(-1.0),
                    row.get::<_, Option<f64>>(7)?.unwrap_or(-1.0),
                    row.get::<_, Option<i64>>(8)?.unwrap_or(0),
                    aesthetic(&point).unwrap_or(-1.0),
                    row.get::<_, i64>(10)?,
                    row.get::<_, Option<i64>>(11)?
                        .map_or(String::new(), |h| format!("{:016x}", h as u64)),
                ))
            })
            .unwrap();
        for row in rows {
            writeln!(out, "{}", row.unwrap()).unwrap();
        }

        let today = chrono::Utc::now().timestamp_millis().div_euclid(DAY_MS);
        let collections = crate::collections::collections(&conn, today).unwrap();
        let memory = collections
            .memories
            .iter()
            .find(|m| m.from_day <= last && m.to_day >= first && m.from_day >= first - 3)
            .expect("no memory for the trip");
        println!(
            "memory {:?} {:?}: {} of {} photos",
            memory.kind,
            memory.title,
            memory.photos.len(),
            memory.count
        );
        let mut out = std::fs::File::create(dir.join("memory.tsv")).unwrap();
        for fingerprint in &memory.photos {
            writeln!(out, "{fingerprint}").unwrap();
        }
    }

    #[test]
    fn sketches_tell_similarity() {
        // Two points at a known angle, in a few of the 512 dimensions.
        let point = |angle: f32| {
            let mut p = vec![0.0; crate::clip::DIMENSIONS];
            p[0] = angle.cos();
            p[1] = angle.sin();
            p
        };
        let a = sketch(&point(0.0)).unwrap();
        assert_eq!(similarity(&a, &a), 1.0);
        for cosine in [0.95f32, 0.9, 0.8, 0.5] {
            let b = sketch(&point(cosine.acos())).unwrap();
            let estimate = similarity(&a, &b);
            assert!((estimate - cosine).abs() < 0.05, "{cosine}: {estimate}");
        }
        let bytes = sketch_bytes(&a);
        assert_eq!(bytes.len(), 64);
        assert_eq!(sketch_from_bytes(&bytes), Some(a));
        assert_eq!(sketch(&[]), None);
    }

    #[test]
    fn aesthetic_weights_are_read() {
        assert_eq!(AESTHETIC.len(), (crate::clip::DIMENSIONS + 1) * 4);
        // A zero point scores the bias alone.
        let zero = vec![0.0; crate::clip::DIMENSIONS];
        assert!((aesthetic(&zero).unwrap() - 3.4215).abs() < 1e-3);
        assert_eq!(aesthetic(&[]), None);
    }
}
