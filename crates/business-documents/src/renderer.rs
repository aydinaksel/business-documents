use document_layout::{Canvas, DocumentBuilder, LayoutProblem};

use crate::letterhead::Letterhead;
use crate::page::Page;
use crate::page_plan::PagePlan;
use crate::pagination::paginate;
use crate::problem::{DocumentProblem, Reason};
use crate::provenance::Provenance;
use crate::sections::{
    COMMENTS_STEPS, DetailBox, Party, SIGNATURE_SLOTS, SIGNATURE_STEPS, Slot, TotalRow,
    comment_columns, draw_comments, draw_continuation, draw_details, draw_document_number,
    draw_page_indicator, draw_party, draw_signatures, draw_totals, party_steps, rows_steps,
};
use crate::table::{ColumnHeading, TableLine, draw_table, uniform_row_steps};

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
            Self::Details(detail_box) => rows_steps(detail_box.row_count()),
            Self::Party(party_box) => party_steps(party_box.party),
        }
    }

    fn draw(&self, canvas: &mut Canvas, page: Page, slot: Slot) {
        match self {
            Self::Details(detail_box) => draw_details(canvas, page, slot, detail_box),
            Self::Party(party_box) => draw_party(
                canvas,
                slot,
                party_box.key,
                party_box.heading,
                party_box.party,
            ),
        }
    }
}

pub(crate) enum ClosingBlock<'content> {
    Totals(Vec<TotalRow<'content>>),
    Signatures,
}

impl ClosingBlock<'_> {
    pub(crate) const fn slots(&self) -> u16 {
        match self {
            Self::Totals(_) => 1,
            Self::Signatures => SIGNATURE_SLOTS,
        }
    }

    fn steps(&self) -> u16 {
        match self {
            Self::Totals(rows) => rows_steps(rows.len()),
            Self::Signatures => SIGNATURE_STEPS,
        }
    }

    fn draw(&self, canvas: &mut Canvas, page: Page, first_step: u16) {
        match self {
            Self::Totals(rows) => draw_totals(canvas, page, first_step, rows),
            Self::Signatures => draw_signatures(canvas, page, first_step),
        }
    }
}

pub(crate) struct Closing<'content> {
    pub(crate) comments: Option<&'content [String]>,
    pub(crate) block: ClosingBlock<'content>,
}

impl Closing<'_> {
    fn steps(&self) -> u16 {
        let comments_steps = self.comments.map_or(0, |_| COMMENTS_STEPS);
        self.block.steps().max(comments_steps)
    }

    fn draw(&self, canvas: &mut Canvas, page: Page, first_step: u16) {
        if let Some(comments) = self.comments {
            let slot = Slot {
                first_column: 0,
                columns: comment_columns(page, self.block.slots()),
                first_step,
                steps: self.steps(),
            };
            draw_comments(canvas, slot, comments);
        }
        self.block.draw(canvas, page, first_step);
    }
}

pub(crate) struct Description<'content, Line> {
    pub(crate) page: Page,
    pub(crate) letterhead: &'content Letterhead,
    pub(crate) provenance: &'content Provenance,
    pub(crate) title: &'static str,
    pub(crate) number: &'content str,
    pub(crate) header: Vec<Vec<Panel<'content>>>,
    pub(crate) lines: &'content [Line],
    pub(crate) column_headings: Vec<ColumnHeading<'content>>,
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

    pub(crate) fn refuse_overfull_boxes(&self) -> Result<(), DocumentProblem> {
        let maximum = usize::from(self.page.maximum_detail_rows);
        for panel in self.header.iter().flatten() {
            let Panel::Details(detail_box) = panel else {
                continue;
            };
            let rows = detail_box.row_count();
            if rows > maximum {
                return Err(DocumentProblem::new(
                    detail_box.key,
                    Reason::TooManyRows { rows, maximum },
                ));
            }
        }
        Ok(())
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
                &self.column_headings,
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
            self.provenance.draw(&mut canvas, self.page);
            builder.push_page(canvas);
        }
        Ok(builder)
    }

    fn draw_header(&self, canvas: &mut Canvas, plan: &PagePlan) {
        for (row, &first_step) in self.header.iter().zip(&plan.header_row_steps) {
            let row_steps = row.iter().map(Panel::steps).max().unwrap_or(0);
            for (position, panel) in (0..).zip(row) {
                let slot = Slot {
                    first_column: self.page.panel_first_column(position),
                    columns: self.page.panel_columns_at(position),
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
