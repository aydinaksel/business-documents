use crate::letterhead::LETTERHEAD_STEPS;
use crate::sections::PARTY_BAND_STEPS;
use crate::style::ROW_STEPS;

const LETTERHEAD_GAP_STEPS: u16 = 2;
const DETAILS_GAP_STEPS: u16 = 1;
const TABLE_GAP_STEPS: u16 = 4;
const CONTINUED_PAGE_ROWS_END_STEP: u16 = 120;
const CLOSING_END_STEP: u16 = 119;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PagePlan {
    pub(crate) details_step: u16,
    pub(crate) parties_step: u16,
    pub(crate) table_step: u16,
    pub(crate) closing_step: u16,
}

impl PagePlan {
    pub(crate) const fn new(details_steps: u16, closing_steps: u16) -> Self {
        let details_step = LETTERHEAD_STEPS.saturating_add(LETTERHEAD_GAP_STEPS);
        let parties_step = details_step
            .saturating_add(details_steps)
            .saturating_add(DETAILS_GAP_STEPS);
        let table_step = parties_step
            .saturating_add(PARTY_BAND_STEPS)
            .saturating_add(TABLE_GAP_STEPS);
        Self {
            details_step,
            parties_step,
            table_step,
            closing_step: CLOSING_END_STEP.saturating_sub(closing_steps),
        }
    }

    pub(crate) const fn first_row_step(self) -> u16 {
        self.table_step.saturating_add(ROW_STEPS)
    }

    pub(crate) const fn last_page_row_steps(self) -> u16 {
        self.closing_step
            .saturating_sub(TABLE_GAP_STEPS)
            .saturating_sub(self.first_row_step())
    }

    pub(crate) const fn continued_page_row_steps(self) -> u16 {
        CONTINUED_PAGE_ROWS_END_STEP.saturating_sub(self.first_row_step())
    }
}

#[cfg(test)]
mod tests {
    use super::PagePlan;

    #[test]
    fn six_detail_rows_and_five_totals_keep_the_designed_positions() {
        let plan = PagePlan::new(18, 15);
        assert_eq!(
            plan,
            PagePlan {
                details_step: 14,
                parties_step: 33,
                table_step: 47,
                closing_step: 104,
            }
        );
        assert_eq!(plan.first_row_step(), 50);
        assert_eq!(plan.last_page_row_steps(), 50);
        assert_eq!(plan.continued_page_row_steps(), 70);
    }

    #[test]
    fn every_extra_detail_row_moves_the_table_down_by_one_row() {
        let designed = PagePlan::new(18, 15);
        let taller = PagePlan::new(21, 15);
        assert_eq!(taller.table_step, designed.table_step + 3);
        assert_eq!(taller.closing_step, designed.closing_step);
    }
}
