//! Sheet geometry and film modes.
//!
//! The output is a fixed 3000x2100 landscape sheet with a header band for the
//! memo; the grid below it changes per film mode.

pub(crate) const SHEET_WIDTH: u32 = 3000;
pub(crate) const SHEET_HEIGHT: u32 = 2100;
pub(crate) const MARGIN: u32 = 144;
pub(crate) const GAP: u32 = 8;
pub(crate) const HEADER_H: u32 = 140; // memo band at the top of the sheet

/// Each mode picks a grid sized to hold roughly one roll, and a cell
/// orientation. Half-frame is the only portrait-cell mode; scanners emit every
/// other format landscape, so those cells are landscape too.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilmMode {
    Half,
    Full35,
    F645,
    F66,
    F67,
}

impl FilmMode {
    pub(crate) fn parse(s: &str) -> Result<Self, String> {
        match s {
            "half" => Ok(Self::Half),
            "35mm" => Ok(Self::Full35),
            "645" => Ok(Self::F645),
            "66" => Ok(Self::F66),
            "67" => Ok(Self::F67),
            other => Err(format!("unknown film mode: {other}")),
        }
    }

    /// (columns, rows)
    pub(crate) fn grid(self) -> (u32, u32) {
        match self {
            Self::Half => (12, 6),  // 72 portrait frames
            Self::Full35 => (7, 6), // 42 landscape frames
            Self::F645 => (4, 4),   // 16
            Self::F66 => (4, 3),    // 12
            Self::F67 => (4, 3),    // 12
        }
    }

    pub(crate) fn cell_landscape(self) -> bool {
        !matches!(self, Self::Half)
    }

    pub(crate) fn capacity(self) -> usize {
        let (c, r) = self.grid();
        (c * r) as usize
    }

    pub(crate) fn cell_dims(self) -> (u32, u32) {
        let (cols, rows) = self.grid();
        let avail_w = SHEET_WIDTH - MARGIN * 2;
        let avail_h = SHEET_HEIGHT - MARGIN * 2 - HEADER_H;
        let cw = (avail_w - GAP * (cols - 1)) / cols;
        let ch = (avail_h - GAP * (rows - 1)) / rows;
        (cw, ch)
    }

    pub(crate) fn cell_origin(self, index: usize) -> (u32, u32) {
        let (cols, _) = self.grid();
        let (cw, ch) = self.cell_dims();
        let row = (index as u32) / cols;
        let col = (index as u32) % cols;
        let x = MARGIN + col * (cw + GAP);
        let y = MARGIN + HEADER_H + row * (ch + GAP);
        (x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_MODES: [FilmMode; 5] = [
        FilmMode::Half,
        FilmMode::Full35,
        FilmMode::F645,
        FilmMode::F66,
        FilmMode::F67,
    ];

    #[test]
    fn mode_parsing_and_orientation() {
        assert!(FilmMode::parse("35mm").is_ok());
        assert!(FilmMode::parse("half").is_ok());
        assert!(FilmMode::parse("nope").is_err());
        assert!(!FilmMode::Half.cell_landscape());
        assert!(FilmMode::Full35.cell_landscape());
        assert!(FilmMode::F66.cell_landscape());
    }

    #[test]
    fn every_mode_grid_fits_inside_the_sheet() {
        for mode in ALL_MODES {
            let (cw, ch) = mode.cell_dims();
            assert!(cw > 0 && ch > 0, "positive cell dims");
            let (x, y) = mode.cell_origin(mode.capacity() - 1);
            assert!(
                x + cw <= SHEET_WIDTH - MARGIN,
                "last cell within right margin"
            );
            assert!(
                y + ch <= SHEET_HEIGHT - MARGIN,
                "last cell within bottom margin"
            );
            assert!(y >= MARGIN + HEADER_H, "grid starts below the header band");
        }
        // Half is the only portrait-cell mode.
        let (hw, hh) = FilmMode::Half.cell_dims();
        assert!(hh > hw, "half-frame cells are portrait");
        let (fw, fh) = FilmMode::Full35.cell_dims();
        assert!(fw > fh, "35mm cells are landscape");
    }
}
