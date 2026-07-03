//! The Tauri command layer: the two IPC entry points the frontend calls, plus
//! their DTOs and progress events. All heavy work is delegated to the pure
//! `render` functions and parallelized with rayon.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use image::DynamicImage;
use rayon::prelude::*;
use serde::Serialize;
use tauri::{Emitter, Window};

use crate::geometry::FilmMode;
use crate::naming::{build_output_path, file_name_of, is_accepted, natural_cmp};
use crate::render::{compose_sheet, encode_sheet, make_preview, make_thumb};

#[derive(Serialize)]
pub(crate) struct Frame {
    path: String,
    #[serde(rename = "fileName")]
    file_name: String,
    thumb: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct AnalyzeResult {
    frames: Vec<Frame>,
    total: usize,
    capacity: usize,
}

#[derive(Clone, Serialize)]
struct Progress {
    phase: String,
    done: usize,
    total: usize,
}

fn emit_progress(window: &Window, phase: &str, done: usize, total: usize) {
    let _ = window.emit(
        "progress",
        Progress {
            phase: phase.to_string(),
            done,
            total,
        },
    );
}

fn thumb_for(path: &str, mode: FilmMode) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    make_thumb(img, mode).ok()
}

/// Decode every path in parallel (None for unreadable/undecodable files),
/// emitting `decode` progress. Shared by render and preview.
fn decode_all(window: &Window, paths: &[String]) -> Vec<Option<DynamicImage>> {
    let total = paths.len();
    let counter = AtomicUsize::new(0);
    paths
        .par_iter()
        .map(|p| {
            let decoded = fs::read(p)
                .ok()
                .and_then(|b| image::load_from_memory(&b).ok());
            let done = counter.fetch_add(1, Ordering::SeqCst) + 1;
            emit_progress(window, "decode", done, total);
            decoded
        })
        .collect()
}

/// Filter to supported images, order them (natural filename order on initial
/// load; input order preserved when `sort` is false, e.g. after a manual
/// reorder or a mode switch), cap to the mode's capacity, and build preview
/// thumbnails. Emits `progress` events while thumbnailing.
#[tauri::command]
pub(crate) async fn analyze_images(
    window: Window,
    paths: Vec<String>,
    mode: String,
    sort: bool,
) -> Result<AnalyzeResult, String> {
    let mode = FilmMode::parse(&mode)?;
    let mut accepted: Vec<(String, String)> = paths
        .iter()
        .filter(|p| is_accepted(Path::new(p)))
        .map(|p| (p.clone(), file_name_of(p)))
        .collect();
    let total = accepted.len();
    if sort {
        accepted.sort_by(|a, b| natural_cmp(&a.1, &b.1));
    }
    accepted.truncate(mode.capacity());

    let count = accepted.len();
    let counter = AtomicUsize::new(0);
    let frames: Vec<Frame> = accepted
        .par_iter()
        .map(|(path, file_name)| {
            let thumb = thumb_for(path, mode);
            let done = counter.fetch_add(1, Ordering::SeqCst) + 1;
            emit_progress(&window, "analyze", done, count);
            Frame {
                path: path.clone(),
                file_name: file_name.clone(),
                thumb,
            }
        })
        .collect();

    // Signal completion so the frontend clears the progress bar (it only hides
    // on the "done" phase); the per-item "analyze" events never reach it.
    emit_progress(&window, "done", count, count);

    Ok(AnalyzeResult {
        frames,
        total,
        capacity: mode.capacity(),
    })
}

/// Decode the given images (already in final order), composite the index sheet
/// for `mode` with an optional `memo` header, JPEG-encode, and write it to
/// `<out_dir>/<file_name>.jpg`. Emits `progress` events across the run.
#[tauri::command]
pub(crate) async fn render_sheet(
    window: Window,
    paths: Vec<String>,
    out_dir: String,
    file_name: String,
    mode: String,
    memo: String,
) -> Result<String, String> {
    let mode = FilmMode::parse(&mode)?;
    let images = decode_all(&window, &paths);

    emit_progress(&window, "compose", 0, 1);
    let sheet = compose_sheet(images, mode, &memo);
    let jpeg = encode_sheet(&sheet)?;

    let out_path = build_output_path(&out_dir, &file_name);
    if let Some(parent) = Path::new(&out_path).parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&out_path, &jpeg).map_err(|e| e.to_string())?;
    emit_progress(&window, "done", 1, 1);
    Ok(out_path)
}

/// Compose the index sheet exactly as `render_sheet` would, but instead of
/// writing to disk return a downscaled JPEG data URL for the on-screen "final
/// output" preview. Emits the same `decode` / `compose` / `done` progress.
#[tauri::command]
pub(crate) async fn preview_sheet(
    window: Window,
    paths: Vec<String>,
    mode: String,
    memo: String,
) -> Result<String, String> {
    let mode = FilmMode::parse(&mode)?;
    let images = decode_all(&window, &paths);

    emit_progress(&window, "compose", 0, 1);
    let sheet = compose_sheet(images, mode, &memo);
    let url = make_preview(&sheet)?;
    emit_progress(&window, "done", 1, 1);
    Ok(url)
}
