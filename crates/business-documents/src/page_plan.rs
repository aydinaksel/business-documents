use crate::letterhead::LETTERHEAD_STEPS;
use crate::page::Page;
use crate::style::ROW_STEPS;

const LETTERHEAD_GAP_STEPS: u16 = 2;
const HEADER_ROW_GAP_STEPS: u16 = 1;
const TABLE_GAP_STEPS: u16 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PagePlan {
    pub(crate) header_row_steps: Vec<u16>,
    pub(crate) table_step: u16,
    pub(crate) closing_step: u16,
    continued_page_rows_end_step: u16,
}

impl PagePlan {
    pub(crate) fn new(page: Page, header_row_heights: &[u16], closing_steps: u16) -> Self {
        let mut next_step = LETTERHEAD_STEPS.saturating_add(LETTERHEAD_GAP_STEPS);
        let mut header_row_steps = Vec::with_capacity(header_row_heights.len());
        for (position, &height) in header_row_heights.iter().enumerate() {
            if position > 0 {
                next_step = next_step.saturating_add(HEADER_ROW_GAP_STEPS);
            }
            header_row_steps.push(next_step);
            next_step = next_step.saturating_add(height);
        }
        Self {
            header_row_steps,
            table_step: next_step.saturating_add(TABLE_GAP_STEPS),
            closing_step: page.closing_end_step().saturating_sub(closing_steps),
            continued_page_rows_end_step: page.continued_page_rows_end_step(),
        }
    }

    pub(crate) const fn first_row_step(&self) -> u16 {
        self.table_step.saturating_add(ROW_STEPS)
    }

    pub(crate) const fn last_page_row_steps(&self) -> u16 {
        self.closing_step
            .saturating_sub(TABLE_GAP_STEPS)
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
    fn portrait_details_and_parties_stack_with_the_table_below() {
        let plan = PagePlan::new(Page::new(Paper::A4, Orientation::Portrait), &[18, 12], 15);
        assert_eq!(plan.header_row_steps, vec![14, 33]);
        assert_eq!(plan.table_step, 49);
        assert_eq!(plan.closing_step, 104);
        assert_eq!(plan.first_row_step(), 52);
        assert_eq!(plan.last_page_row_steps(), 48);
        assert_eq!(plan.continued_page_row_steps(), 68);
    }

    #[test]
    fn one_landscape_header_row_puts_the_table_where_the_packing_list_design_does() {
        let plan = PagePlan::new(Page::new(Paper::A4, Orientation::Landscape), &[15], 0);
        assert_eq!(plan.header_row_steps, vec![14]);
        assert_eq!(plan.table_step, 33);
        assert_eq!(plan.continued_page_row_steps(), 44);
    }

    #[test]
    fn every_extra_detail_row_moves_the_table_down_by_one_row() {
        let designed = PagePlan::new(Page::new(Paper::A4, Orientation::Portrait), &[18, 12], 15);
        let taller = PagePlan::new(Page::new(Paper::A4, Orientation::Portrait), &[21, 12], 15);
        assert_eq!(taller.table_step, designed.table_step + 3);
        assert_eq!(taller.closing_step, designed.closing_step);
    }
}
