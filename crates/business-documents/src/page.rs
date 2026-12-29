use document_layout::Grid;

const MARGIN_LEFT_MM: f32 = 15.0;
const MARGIN_TOP_MM: f32 = 12.0;
const COLUMN_WIDTH_MM: f32 = 1.8;
const STEP_HEIGHT_MM: f32 = 2.25;
const CONTINUED_PAGE_ROWS_FOOTER_GAP_STEPS: u16 = 2;
const CLOSING_FOOTER_GAP_STEPS: u16 = 3;
const PORTRAIT_MAXIMUM_DETAIL_ROWS: u16 = 10;
const LANDSCAPE_MAXIMUM_DETAIL_ROWS: u16 = 6;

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
    Portrait,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "no document is landscape until the orientation comparison is decided"
        )
    )]
    Landscape,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Page {
    pub(crate) grid: Grid,
    pub(crate) columns: u16,
    pub(crate) footer_step: u16,
    pub(crate) panel_columns: u16,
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
        let (columns, footer_step, panel_columns, panels_across) = match (paper, orientation) {
            (Paper::A4, Orientation::Portrait) => (100, 122, 48, 2),
            (Paper::A4, Orientation::Landscape) => (148, 82, 48, 3),
            (Paper::UsLetter, Orientation::Portrait) => (103, 114, 48, 2),
            (Paper::UsLetter, Orientation::Landscape) => (138, 85, 44, 3),
        };
        Self {
            grid: Grid {
                page_width_mm: width_mm,
                page_height_mm: height_mm,
                origin_x_mm: MARGIN_LEFT_MM,
                origin_y_mm: MARGIN_TOP_MM,
                column_width_mm: COLUMN_WIDTH_MM,
                step_height_mm: STEP_HEIGHT_MM,
            },
            columns,
            footer_step,
            panel_columns,
            panels_across,
            maximum_detail_rows,
        }
    }

    pub(crate) const fn continued_page_rows_end_step(self) -> u16 {
        self.footer_step
            .saturating_sub(CONTINUED_PAGE_ROWS_FOOTER_GAP_STEPS)
    }

    pub(crate) const fn closing_end_step(self) -> u16 {
        self.footer_step.saturating_sub(CLOSING_FOOTER_GAP_STEPS)
    }

    pub(crate) fn panel_first_column(self, position: u16, panel_count: u16) -> u16 {
        let spare_columns = self.columns.saturating_sub(self.panel_columns);
        let gaps = u32::from(panel_count.saturating_sub(1));
        u32::from(position)
            .saturating_mul(u32::from(spare_columns))
            .checked_div(gaps)
            .and_then(|first_column| u16::try_from(first_column).ok())
            .unwrap_or(0)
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

    const MINIMUM_MARGIN_MM: f32 = 10.0;

    #[test]
    fn two_portrait_panels_sit_at_either_edge() {
        let page = Page::new(Paper::A4, Orientation::Portrait);
        assert_eq!(page.panel_first_column(0, 2), 0);
        assert_eq!(page.panel_first_column(1, 2), 52);
    }

    #[test]
    fn three_a4_landscape_panels_sit_where_the_packing_list_design_puts_them() {
        let page = Page::new(Paper::A4, Orientation::Landscape);
        let first_columns: Vec<u16> = (0..3)
            .map(|position| page.panel_first_column(position, 3))
            .collect();
        assert_eq!(first_columns, vec![0, 50, 100]);
    }

    #[test]
    fn every_page_fits_its_panels_side_by_side() {
        for page in EVERY_PAGE {
            let gaps = page.panels_across - 1;
            assert!(page.panels_across * page.panel_columns + gaps <= page.columns);
        }
    }

    #[test]
    fn every_page_keeps_a_margin_on_the_paper() {
        for page in EVERY_PAGE {
            let right_margin_mm = page.grid.page_width_mm - page.grid.x_mm(page.columns);
            let bottom_margin_mm =
                page.grid.page_height_mm - page.grid.y_from_top_mm(page.footer_step);
            assert!(
                right_margin_mm >= MINIMUM_MARGIN_MM,
                "{page:?} right margin {right_margin_mm}"
            );
            assert!(
                bottom_margin_mm >= MINIMUM_MARGIN_MM,
                "{page:?} bottom margin {bottom_margin_mm}"
            );
        }
    }
}
