use crate::page_plan::PagePlan;
use crate::table::TableLine;

pub(crate) fn paginate<'lines, Line: TableLine>(
    lines: &'lines [Line],
    plan: &PagePlan,
) -> Vec<&'lines [Line]> {
    let heights: Vec<u16> = lines.iter().map(TableLine::steps).collect();
    split_into_pages(
        &heights,
        plan.continued_page_row_steps(),
        plan.last_page_row_steps(),
    )
    .into_iter()
    .filter_map(|range| lines.get(range))
    .collect()
}

fn split_into_pages(
    heights: &[u16],
    continued_page_steps: u16,
    last_page_steps: u16,
) -> Vec<std::ops::Range<usize>> {
    let mut pages = Vec::new();
    let mut page_start = 0;
    let mut used_steps: u16 = 0;
    for (index, &height) in heights.iter().enumerate() {
        if used_steps.saturating_add(height) > continued_page_steps {
            pages.push(page_start..index);
            page_start = index;
            used_steps = 0;
        }
        used_steps = used_steps.saturating_add(height);
    }
    let last_page_end = heights.len();
    loop {
        let remaining = heights.get(page_start..last_page_end).unwrap_or_default();
        let fitting_rows = rows_fitting(remaining, last_page_steps);
        if fitting_rows == 0 || fitting_rows >= remaining.len() {
            break;
        }
        let split = page_start.saturating_add(fitting_rows);
        pages.push(page_start..split);
        page_start = split;
    }
    pages.push(page_start..last_page_end);
    pages
}

fn rows_fitting(heights: &[u16], available_steps: u16) -> usize {
    let mut used_steps: u16 = 0;
    heights
        .iter()
        .take_while(|&&height| {
            used_steps = used_steps.saturating_add(height);
            used_steps <= available_steps
        })
        .count()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::{prop_assert, prop_assert_eq, proptest};

    use super::split_into_pages;
    use crate::priced_items::{MINIMUM_ROW_STEPS, tallest_row_steps};

    const CONTINUED_PAGE_STEPS: u16 = 70;
    const LAST_PAGE_STEPS: u16 = 50;

    fn pages_for(heights: &[u16]) -> Vec<std::ops::Range<usize>> {
        split_into_pages(heights, CONTINUED_PAGE_STEPS, LAST_PAGE_STEPS)
    }

    #[test]
    fn ten_standard_rows_fit_one_page() {
        assert_eq!(pages_for(&[5; 10]), vec![0..10]);
    }

    #[test]
    fn eleven_standard_rows_leave_room_for_totals_on_a_second_page() {
        assert_eq!(pages_for(&[5; 11]), vec![0..10, 10..11]);
    }

    #[test]
    fn continued_pages_hold_fourteen_standard_rows() {
        assert_eq!(pages_for(&[5; 20]), vec![0..14, 14..20]);
    }

    proptest! {
        #[test]
        fn every_row_lands_on_exactly_one_page_that_it_fits(
            heights in proptest::collection::vec(MINIMUM_ROW_STEPS..=tallest_row_steps(), 1..80),
            last_page_steps in tallest_row_steps()..=LAST_PAGE_STEPS,
        ) {
            let pages = split_into_pages(&heights, CONTINUED_PAGE_STEPS, last_page_steps);
            let mut next_row = 0;
            for (page_index, page) in pages.iter().enumerate() {
                prop_assert_eq!(page.start, next_row);
                prop_assert!(!page.is_empty(), "page {page_index} is empty");
                next_row = page.end;
                let used: u16 = heights[page.clone()].iter().sum();
                let is_last = page_index == pages.len().saturating_sub(1);
                let capacity = if is_last { last_page_steps } else { CONTINUED_PAGE_STEPS };
                prop_assert!(used <= capacity, "page {page_index} uses {used} of {capacity}");
            }
            prop_assert_eq!(next_row, heights.len());
        }
    }
}
