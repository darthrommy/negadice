import { invoke } from "@tauri-apps/api/core";

// Film modes must match FilmMode::parse in src-tauri/src/geometry.rs.
export type FilmModeValue = "half" | "35mm" | "645" | "66" | "67";

// Output sheet dimensions (fixed in src-tauri/src/geometry.rs).
export const SHEET_WIDTH = 3000;
export const SHEET_HEIGHT = 2100;

export interface FilmModeInfo {
  value: FilmModeValue;
  label: string;
  capacity: number;
  cols: number;
  // CSS aspect-ratio for a preview cell (matches the Rust cell orientation).
  cellAspect: string;
}

// cols must match FilmMode::grid in src-tauri/src/geometry.rs.
export const FILM_MODES: FilmModeInfo[] = [
  { value: "half", label: "35mm ハーフ", capacity: 72, cols: 12, cellAspect: "2 / 3" },
  { value: "35mm", label: "35mm", capacity: 42, cols: 7, cellAspect: "3 / 2" },
  { value: "645", label: "645", capacity: 16, cols: 4, cellAspect: "3 / 2" },
  { value: "66", label: "6×6", capacity: 12, cols: 4, cellAspect: "3 / 2" },
  { value: "67", label: "6×7", capacity: 12, cols: 4, cellAspect: "3 / 2" },
];

export function filmModeInfo(value: FilmModeValue): FilmModeInfo {
  return FILM_MODES.find((m) => m.value === value) ?? FILM_MODES[1];
}

// Mirror of the Rust `Frame` / `AnalyzeResult` structs (src-tauri/src/commands.rs).
export interface Frame {
  path: string;
  fileName: string;
  // JPEG data URL for the preview cell, or null if the file could not be decoded.
  thumb: string | null;
}

export interface AnalyzeResult {
  frames: Frame[];
  total: number;
  capacity: number;
}

// Payload of the "progress" event emitted from Rust during analyze/render.
export interface Progress {
  phase: "analyze" | "decode" | "compose" | "done";
  done: number;
  total: number;
}

const ACCEPTED_EXTENSIONS = ["jpg", "jpeg", "png"];

export function isAcceptedPath(path: string): boolean {
  const ext = path.split(".").pop()?.toLowerCase() ?? "";
  return ACCEPTED_EXTENSIONS.includes(ext);
}

/**
 * Filter/sort images and build preview thumbnails in Rust.
 * `sort` is true on initial load (natural filename order) and false when
 * re-thumbnailing an existing, possibly reordered, list (e.g. mode switch).
 */
export function analyzeImages(
  paths: string[],
  mode: FilmModeValue,
  sort: boolean,
): Promise<AnalyzeResult> {
  return invoke<AnalyzeResult>("analyze_images", { paths, mode, sort });
}

/** Composite + JPEG-encode + save the index sheet in Rust. Returns the written path. */
export function renderSheet(
  paths: string[],
  outDir: string,
  fileName: string,
  mode: FilmModeValue,
  memo: string,
): Promise<string> {
  return invoke<string>("render_sheet", { paths, outDir, fileName, mode, memo });
}

/**
 * Compose the real index sheet (same pipeline as `renderSheet`) but return a
 * downscaled JPEG data URL instead of writing to disk — for the on-screen
 * "final output" preview.
 */
export function previewSheet(paths: string[], mode: FilmModeValue, memo: string): Promise<string> {
  return invoke<string>("preview_sheet", { paths, mode, memo });
}
