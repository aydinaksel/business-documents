use crate::letterhead::LETTERHEAD_STEPS;
use crate::page::Page;
use crate::style::{GAP_STEPS, ROW_STEPS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PagePlan {
    pub(crate) header_row_steps: Vec<u16>,
    pub(crate) table_step: u16,
    pub(crate) closing_step: u16,
    continued_page_rows_end_step: u16,
}

impl PagePlan {
    pub(crate) fn new(page: Page, header_row_heights: &[u16], closing_steps: u16) -> Self {
        let mut next_step = LETTERHEAD_STEPS.saturating_add(GAP_STEPS);
        let mut header_row_steps = Vec::with_capacity(header_row_heights.len());
        for (position, &height) in header_row_heights.iter().enumerate() {
            if position > 0 {
                next_step = next_step.saturating_add(GAP_STEPS);
            }
            header_row_steps.push(next_step);
            next_step = next_step.saturating_add(height);
        }
        Self {
            header_row_steps,
            table_step: next_step.saturating_add(GAP_STEPS),
            closing_step: page.closing_end_step().saturating_sub(closing_steps),
            continued_page_rows_end_step: page.continued_page_rows_end_step(),
        }
    }

    pub(crate) const fn first_row_step(&self) -> u16 {
        self.table_step.saturating_add(ROW_STEPS)
    }

    pub(crate) const fn last_page_row_steps(&self) -> u16 {
        self.closing_step
            .saturating_sub(GAP_STEPS)
            .saturating_sub(self.first_row_step())
    }

    pub(crate) const fn continued_page_row_steps(&self) -> u16 {
        self.continued_page_rows_end_step
            .saturating_sub(self.first_row_step())
    }
}

#[cfg(test)]
mod tests {
    use super::PagePlan;
    use crate::page::{Orientation, Page, Paper};

    #[test]
    fn every_section_sits_one_row_below_the_last() {
        let page = Page::new(Paper::A4, Orientation::Portrait);
        let plan = PagePlan::new(page, &[18, 12], 15);
        assert_eq!(plan.header_row_steps, vec![15, 36]);
        assert_eq!(plan.table_step, 51);
        assert_eq!(plan.closing_step, 104);
        assert_eq!(plan.first_row_step(), 54);
        assert_eq!(plan.last_page_row_steps(), 47);
        assert_eq!(plan.continued_page_row_steps(), 65);
    }

    #[test]
    fn every_extra_detail_row_moves_the_table_down_by_one_row() {
        let page = Page::new(Paper::A4, Orientation::Portrait);
        let designed = PagePlan::new(page, &[18, 12], 15);
        let taller = PagePlan::new(page, &[21, 12], 15);
        assert_eq!(taller.table_step, designed.table_step + 3);
        assert_eq!(taller.closing_step, designed.closing_step);
    }
}
