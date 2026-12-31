use document_layout::{Canvas, DocumentBuilder, LayoutProblem};

use crate::letterhead::Letterhead;
use crate::page::Page;
use crate::page_plan::PagePlan;
use crate::pagination::paginate;
use crate::sections::{
    COMMENTS_STEPS, DetailBox, Party, Slot, TotalRow, draw_comments, draw_continuation,
    draw_details, draw_document_number, draw_page_indicator, draw_party, draw_totals, party_steps,
    rows_steps,
};
use crate::table::{TableLine, draw_table, uniform_row_steps};

pub(crate) struct PartyBox<'content> {
    pub(crate) key: &'static str,
    pub(crate) heading: &'static str,
    pub(crate) party: Option<&'content Party>,
}

pub(crate) enum Panel<'content> {
    Details(DetailBox<'content>),
    Party(PartyBox<'content>),
}

impl Panel<'_> {
    fn steps(&self) -> u16 {
        match self {
            Self::Details(detail_box) => rows_steps(detail_box.rows.len()),
            Self::Party(party_box) => party_steps(party_box.party),
        }
    }

    fn draw(&self, canvas: &mut Canvas, page: Page, slot: Slot) {
        match self {
            Self::Details(detail_box) => draw_details(canvas, page, slot, detail_box),
            Self::Party(party_box) => draw_party(
                canvas,
                page,
                slot,
                party_box.key,
                party_box.heading,
                party_box.party,
            ),
        }
    }
}

pub(crate) struct Closing<'content> {
    pub(crate) comments: Option<&'content [String]>,
    pub(crate) totals: Vec<TotalRow<'content>>,
}

impl Closing<'_> {
    fn steps(&self) -> u16 {
        let comments_steps = self.comments.map_or(0, |_| COMMENTS_STEPS);
        rows_steps(self.totals.len()).max(comments_steps)
    }

    fn draw(&self, canvas: &mut Canvas, page: Page, first_step: u16) {
        if let Some(comments) = self.comments {
            draw_comments(canvas, page, first_step, comments);
        }
        draw_totals(canvas, page, first_step, &self.totals);
    }
}

pub(crate) struct Description<'content, Line> {
    pub(crate) page: Page,
    pub(crate) letterhead: &'content Letterhead,
    pub(crate) title: &'static str,
    pub(crate) number: &'content str,
    pub(crate) header: Vec<Vec<Panel<'content>>>,
    pub(crate) lines: &'content [Line],
    pub(crate) closing: Closing<'content>,
}

impl<Line: TableLine> Description<'_, Line> {
    pub(crate) fn plan(&self) -> PagePlan {
        let row_heights: Vec<u16> = self
            .header
            .iter()
            .map(|row| row.iter().map(Panel::steps).max().unwrap_or(0))
            .collect();
        PagePlan::new(self.page, &row_heights, self.closing.steps())
    }

    pub(crate) fn render(&self) -> Result<Vec<u8>, LayoutProblem> {
        self.build()?.finish()
    }

    #[cfg(test)]
    pub(crate) fn render_svg(&self) -> Result<Vec<String>, LayoutProblem> {
        Ok(self.build()?.svg_pages())
    }

    fn build(&self) -> Result<DocumentBuilder, LayoutProblem> {
        let letterhead = self.letterhead;
        let mut builder =
            DocumentBuilder::new(&format!("{} {}", self.title, self.number), self.page.grid);
        let logo = builder.add_image(letterhead.logo())?;
        let plan = self.plan();
        let row_steps = uniform_row_steps(self.lines);
        let pages = paginate(self.lines, row_steps, &plan);
        let page_count = pages.len();
        let mut first_line_position = 0;
        for (page_index, page_lines) in pages.into_iter().enumerate() {
            let mut canvas = builder.blank_page();
            letterhead.draw(&mut canvas, self.page, &logo, self.title);
            self.draw_header(&mut canvas, &plan);
            draw_table(
                &mut canvas,
                self.page,
                &plan,
                first_line_position,
                page_lines,
                row_steps,
            );
            first_line_position = first_line_position.saturating_add(page_lines.len());
            let page_number = page_index.saturating_add(1);
            if page_number == page_count {
                self.closing.draw(&mut canvas, self.page, plan.closing_step);
            } else {
                draw_continuation(&mut canvas, self.page, page_number.saturating_add(1));
            }
            draw_document_number(&mut canvas, self.page, self.number);
            draw_page_indicator(&mut canvas, self.page, page_number, page_count);
            builder.push_page(canvas);
        }
        Ok(builder)
    }

    fn draw_header(&self, canvas: &mut Canvas, plan: &PagePlan) {
        for (row, &first_step) in self.header.iter().zip(&plan.header_row_steps) {
            let panel_count = u16::try_from(row.len()).unwrap_or(u16::MAX);
            let row_steps = row.iter().map(Panel::steps).max().unwrap_or(0);
            for (position, panel) in (0..).zip(row) {
                let first_column = self.page.panel_first_column(position, panel_count);
                let slot = Slot {
                    first_column,
                    first_step,
                    steps: row_steps,
                };
                panel.draw(canvas, self.page, slot);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn widest_header_row(&self) -> usize {
        self.header.iter().map(Vec::len).max().unwrap_or(0)
    }
}
