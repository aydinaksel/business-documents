use document_layout::{Canvas, DocumentBuilder, Grid, LayoutProblem};

use crate::letterhead::Letterhead;
use crate::page_plan::PagePlan;
use crate::pagination::paginate;
use crate::sections::{
    COMMENTS_STEPS, Comments, DetailRow, Party, TotalRow, draw_comments, draw_details,
    draw_page_number, draw_party, draw_totals, rows_steps,
};
use crate::style::RIGHT_HALF_FIRST_COLUMN;
use crate::table::{TableLine, draw_table};

pub(crate) struct PartyBox<'content> {
    pub(crate) heading: &'static str,
    pub(crate) party: Option<&'content Party>,
}

pub(crate) struct Closing<'content> {
    pub(crate) comments: Option<&'content Comments>,
    pub(crate) totals: Vec<TotalRow<'content>>,
}

impl Closing<'_> {
    fn steps(&self) -> u16 {
        let comments_steps = self.comments.map_or(0, |_| COMMENTS_STEPS);
        rows_steps(self.totals.len()).max(comments_steps)
    }

    fn draw(&self, canvas: &mut Canvas, first_step: u16) {
        if let Some(comments) = self.comments {
            draw_comments(canvas, first_step, comments);
        }
        draw_totals(canvas, first_step, &self.totals);
    }
}

pub(crate) struct Description<'content, Line> {
    pub(crate) title: &'static str,
    pub(crate) number: &'content str,
    pub(crate) left_details: Vec<DetailRow<'content>>,
    pub(crate) right_details: Vec<DetailRow<'content>>,
    pub(crate) left_party: PartyBox<'content>,
    pub(crate) right_party: PartyBox<'content>,
    pub(crate) lines: &'content [Line],
    pub(crate) closing: Closing<'content>,
}

impl<Line: TableLine> Description<'_, Line> {
    pub(crate) fn plan(&self) -> PagePlan {
        let tallest_details = self.left_details.len().max(self.right_details.len());
        PagePlan::new(rows_steps(tallest_details), self.closing.steps())
    }

    pub(crate) fn render(&self, letterhead: &Letterhead) -> Result<Vec<u8>, LayoutProblem> {
        let mut builder = DocumentBuilder::new(
            &format!("{} {}", self.title, self.number),
            Grid::A4_PORTRAIT,
        );
        let logo = builder.add_image(letterhead.logo())?;
        let plan = self.plan();
        let pages = paginate(self.lines, plan);
        let page_count = pages.len();
        for (page_index, page_lines) in pages.into_iter().enumerate() {
            let mut canvas = builder.blank_page();
            letterhead.draw(&mut canvas, &logo, self.title);
            self.draw_header(&mut canvas, plan);
            draw_table(&mut canvas, plan, page_lines);
            let page_number = page_index.saturating_add(1);
            if page_number == page_count {
                self.closing.draw(&mut canvas, plan.closing_step);
            }
            draw_page_number(&mut canvas, page_number, page_count);
            builder.push_page(canvas);
        }
        builder.finish()
    }

    fn draw_header(&self, canvas: &mut Canvas, plan: PagePlan) {
        draw_details(canvas, 0, plan.details_step, &self.left_details);
        draw_details(
            canvas,
            RIGHT_HALF_FIRST_COLUMN,
            plan.details_step,
            &self.right_details,
        );
        for (first_column, party_box) in [
            (0, &self.left_party),
            (RIGHT_HALF_FIRST_COLUMN, &self.right_party),
        ] {
            draw_party(
                canvas,
                first_column,
                plan.parties_step,
                party_box.heading,
                party_box.party,
            );
        }
    }
}
