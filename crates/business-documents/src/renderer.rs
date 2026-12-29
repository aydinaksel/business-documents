use document_layout::{Canvas, DocumentBuilder, LayoutProblem};

use crate::letterhead::Letterhead;
use crate::page::Page;
use crate::page_plan::PagePlan;
use crate::pagination::paginate;
use crate::sections::{
    COMMENTS_STEPS, DetailBox, Party, TotalRow, draw_comments, draw_details, draw_page_number,
    draw_party, draw_totals, party_steps, rows_steps,
};
use crate::style::GAP_STEPS;
use crate::table::{TableLine, draw_table};

pub(crate) struct PartyBox<'content> {
    pub(crate) key: &'static str,
    pub(crate) heading: &'static str,
    pub(crate) party: Option<&'content Party>,
}

pub(crate) enum Panel<'content> {
    Details(DetailBox<'content>),
    Party(PartyBox<'content>),
    Stack(Vec<Panel<'content>>),
}

impl Panel<'_> {
    fn steps(&self) -> u16 {
        match self {
            Self::Details(detail_box) => rows_steps(detail_box.rows.len()),
            Self::Party(party_box) => party_steps(party_box.party),
            Self::Stack(panels) => {
                let gaps = u16::try_from(panels.len().saturating_sub(1)).unwrap_or(u16::MAX);
                panels
                    .iter()
                    .map(Panel::steps)
                    .fold(GAP_STEPS.saturating_mul(gaps), u16::saturating_add)
            }
        }
    }

    fn draw(&self, canvas: &mut Canvas, page: Page, first_column: u16, first_step: u16) {
        match self {
            Self::Details(detail_box) => {
                draw_details(canvas, page, first_column, first_step, detail_box);
            }
            Self::Party(party_box) => draw_party(
                canvas,
                page,
                first_column,
                first_step,
                party_box.key,
                party_box.heading,
                party_box.party,
            ),
            Self::Stack(panels) => {
                let mut panel_step = first_step;
                for panel in panels {
                    panel.draw(canvas, page, first_column, panel_step);
                    panel_step = panel_step
                        .saturating_add(panel.steps())
                        .saturating_add(GAP_STEPS);
                }
            }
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
        let pages = paginate(self.lines, &plan);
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
            );
            first_line_position = first_line_position.saturating_add(page_lines.len());
            let page_number = page_index.saturating_add(1);
            if page_number == page_count {
                self.closing.draw(&mut canvas, self.page, plan.closing_step);
            }
            draw_page_number(&mut canvas, self.page, page_number, page_count);
            builder.push_page(canvas);
        }
        Ok(builder)
    }

    fn draw_header(&self, canvas: &mut Canvas, plan: &PagePlan) {
        for (row, &first_step) in self.header.iter().zip(&plan.header_row_steps) {
            let panel_count = u16::try_from(row.len()).unwrap_or(u16::MAX);
            for (position, panel) in (0..).zip(row) {
                let first_column = self.page.panel_first_column(position, panel_count);
                panel.draw(canvas, self.page, first_column, first_step);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn widest_header_row(&self) -> usize {
        self.header.iter().map(Vec::len).max().unwrap_or(0)
    }
}
