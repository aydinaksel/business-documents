use document_layout::Grid;

pub(crate) const PANEL_COLUMNS: u16 = 48;
const CONTINUED_PAGE_ROWS_FOOTER_GAP_STEPS: u16 = 2;
const CLOSING_FOOTER_GAP_STEPS: u16 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Page {
    pub(crate) grid: Grid,
    pub(crate) columns: u16,
    pub(crate) footer_step: u16,
}

impl Page {
    pub(crate) const A4_PORTRAIT: Self = Self {
        grid: Grid::A4_PORTRAIT,
        columns: 100,
        footer_step: 122,
    };

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the packing list will be the first landscape document"
        )
    )]
    pub(crate) const A4_LANDSCAPE: Self = Self {
        grid: Grid::A4_LANDSCAPE,
        columns: 148,
        footer_step: 82,
    };

    pub(crate) const fn continued_page_rows_end_step(self) -> u16 {
        self.footer_step
            .saturating_sub(CONTINUED_PAGE_ROWS_FOOTER_GAP_STEPS)
    }

    pub(crate) const fn closing_end_step(self) -> u16 {
        self.footer_step.saturating_sub(CLOSING_FOOTER_GAP_STEPS)
    }

    #[cfg(test)]
    pub(crate) const fn panel_capacity(self) -> u16 {
        match self.columns.checked_div(PANEL_COLUMNS) {
            Some(capacity) => capacity,
            None => 0,
        }
    }

    pub(crate) fn panel_first_column(self, position: u16, panel_count: u16) -> u16 {
        let spare_columns = self.columns.saturating_sub(PANEL_COLUMNS);
        let gaps = u32::from(panel_count.saturating_sub(1));
        u32::from(position)
            .saturating_mul(u32::from(spare_columns))
            .checked_div(gaps)
            .and_then(|first_column| u16::try_from(first_column).ok())
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::{PANEL_COLUMNS, Page};

    #[test]
    fn two_portrait_panels_sit_at_either_edge() {
        let page = Page::A4_PORTRAIT;
        assert_eq!(page.panel_first_column(0, 2), 0);
        assert_eq!(page.panel_first_column(1, 2), 52);
    }

    #[test]
    fn three_landscape_panels_spread_across_the_page() {
        let page = Page::A4_LANDSCAPE;
        let first_columns: Vec<u16> = (0..3)
            .map(|position| page.panel_first_column(position, 3))
            .collect();
        assert_eq!(first_columns, vec![0, 50, 100]);
        assert_eq!(first_columns[2] + PANEL_COLUMNS, page.columns);
    }

    #[test]
    fn a_page_holds_only_the_panels_that_fit_side_by_side() {
        assert_eq!(Page::A4_PORTRAIT.panel_capacity(), 2);
        assert_eq!(Page::A4_LANDSCAPE.panel_capacity(), 3);
    }

    #[test]
    fn the_content_area_ends_inside_the_paper() {
        for page in [Page::A4_PORTRAIT, Page::A4_LANDSCAPE] {
            let right_edge_mm = page.grid.x_mm(page.columns);
            let footer_mm = page.grid.y_from_top_mm(page.footer_step);
            assert!(right_edge_mm <= page.grid.page_width_mm - page.grid.origin_x_mm + 1.0);
            assert!(footer_mm < page.grid.page_height_mm);
        }
    }
}
