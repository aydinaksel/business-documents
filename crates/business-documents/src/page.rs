use document_layout::Grid;

use crate::style::{GAP_COLUMNS, GAP_STEPS};

const MARGIN_TOP_MM: f32 = 12.0;
const COLUMN_WIDTH_MM: f32 = 1.8;
const STEP_HEIGHT_MM: f32 = 2.25;
const PORTRAIT_MAXIMUM_DETAIL_ROWS: u16 = 10;
const LANDSCAPE_MAXIMUM_DETAIL_ROWS: u16 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paper {
    A4,
    UsLetter,
}

impl Paper {
    const fn size_mm(self) -> (f32, f32) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::UsLetter => (215.9, 279.4),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Orientation {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "every document built so far prints landscape")
    )]
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Page {
    pub(crate) grid: Grid,
    pub(crate) columns: u16,
    pub(crate) footer_step: u16,
    pub(crate) reference_panel_columns: u16,
    pub(crate) document_panel_columns: u16,
    pub(crate) panel_columns: u16,
    pub(crate) detail_label_columns: u16,
    pub(crate) panels_across: u16,
    pub(crate) maximum_detail_rows: u16,
}

impl Page {
    pub(crate) const fn new(paper: Paper, orientation: Orientation) -> Self {
        let (short_side_mm, long_side_mm) = paper.size_mm();
        let (width_mm, height_mm, maximum_detail_rows) = match orientation {
            Orientation::Portrait => (short_side_mm, long_side_mm, PORTRAIT_MAXIMUM_DETAIL_ROWS),
            Orientation::Landscape => (long_side_mm, short_side_mm, LANDSCAPE_MAXIMUM_DETAIL_ROWS),
        };
        let (panels_across, detail_label_columns, footer_step, centring_margin_mm): (
            u16,
            u16,
            u16,
            f32,
        ) = match (paper, orientation) {
            (Paper::A4, Orientation::Portrait) => (2, 24, 122, 15.0),
            (Paper::A4, Orientation::Landscape) => (4, 13, 82, 15.3),
            (Paper::UsLetter, Orientation::Portrait) => (2, 24, 114, 17.95),
            (Paper::UsLetter, Orientation::Landscape) => (4, 13, 85, 10.1),
        };
        let (reference_panel_columns, document_panel_columns, panel_columns): (u16, u16, u16) =
            match (paper, orientation) {
                (_, Orientation::Portrait) => (48, 48, 48),
                (Paper::A4, Orientation::Landscape) => (37, 33, 33),
                (Paper::UsLetter, Orientation::Landscape) => (37, 31, 32),
            };
        let columns = reference_panel_columns
            .saturating_add(document_panel_columns)
            .saturating_add(panel_columns.saturating_mul(panels_across.saturating_sub(2)))
            .saturating_add(GAP_COLUMNS.saturating_mul(panels_across.saturating_sub(1)));
        Self {
            grid: Grid {
                page_width_mm: width_mm,
                page_height_mm: height_mm,
                origin_x_mm: centring_margin_mm,
                origin_y_mm: MARGIN_TOP_MM,
                column_width_mm: COLUMN_WIDTH_MM,
                step_height_mm: STEP_HEIGHT_MM,
            },
            columns,
            footer_step,
            reference_panel_columns,
            document_panel_columns,
            panel_columns,
            detail_label_columns,
            panels_across,
            maximum_detail_rows,
        }
    }

    pub(crate) const fn continued_page_rows_end_step(self) -> u16 {
        self.footer_step.saturating_sub(GAP_STEPS)
    }

    pub(crate) const fn closing_end_step(self) -> u16 {
        self.footer_step.saturating_sub(GAP_STEPS)
    }

    pub(crate) const fn panel_columns_at(self, position: u16) -> u16 {
        match position {
            0 => self.reference_panel_columns,
            1 => self.document_panel_columns,
            _ => self.panel_columns,
        }
    }

    pub(crate) fn panel_first_column(self, position: u16) -> u16 {
        (0..position)
            .map(|earlier| self.panel_columns_at(earlier).saturating_add(GAP_COLUMNS))
            .fold(0, u16::saturating_add)
    }
}

#[cfg(test)]
pub(crate) const EVERY_PAGE: [Page; 4] = [
    Page::new(Paper::A4, Orientation::Portrait),
    Page::new(Paper::A4, Orientation::Landscape),
    Page::new(Paper::UsLetter, Orientation::Portrait),
    Page::new(Paper::UsLetter, Orientation::Landscape),
];

#[cfg(test)]
mod tests {
    use super::{EVERY_PAGE, Orientation, Page, Paper};
    use crate::style::GAP_COLUMNS;

    const MINIMUM_MARGIN_MM: f32 = 10.0;
    const CENTRING_TOLERANCE_MM: f32 = 0.01;

    #[test]
    fn panels_sit_one_gap_apart_and_reach_both_edges() {
        for page in EVERY_PAGE {
            let across = page.panels_across;
            for position in 1..across {
                let previous_end =
                    page.panel_first_column(position - 1) + page.panel_columns_at(position - 1);
                assert_eq!(
                    page.panel_first_column(position) - previous_end,
                    GAP_COLUMNS
                );
            }
            assert_eq!(
                page.panel_first_column(across - 1) + page.panel_columns_at(across - 1),
                page.columns
            );
        }
    }

    #[test]
    fn every_page_is_centred_on_its_paper_with_a_margin() {
        for page in EVERY_PAGE {
            let left_margin_mm = page.grid.origin_x_mm;
            let right_margin_mm = page.grid.page_width_mm - page.grid.x_mm(page.columns);
            let bottom_margin_mm =
                page.grid.page_height_mm - page.grid.y_from_top_mm(page.footer_step);
            assert!(
                (left_margin_mm - right_margin_mm).abs() < CENTRING_TOLERANCE_MM,
                "{page:?} is off centre"
            );
            assert!(left_margin_mm >= MINIMUM_MARGIN_MM, "{page:?} side margin");
            assert!(
                bottom_margin_mm >= MINIMUM_MARGIN_MM,
                "{page:?} bottom margin"
            );
        }
    }

    #[test]
    fn a4_portrait_keeps_its_hundred_columns() {
        assert_eq!(Page::new(Paper::A4, Orientation::Portrait).columns, 100);
    }
}
