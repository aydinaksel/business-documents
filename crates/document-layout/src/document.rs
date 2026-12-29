use printpdf::{Mm, PdfDocument, PdfPage, PdfSaveOptions, RawImage};

use crate::LayoutProblem;
use crate::canvas::{Canvas, Image, UsedCharacters};
use crate::fonts::Fonts;
use crate::grid::Grid;
use crate::svg::svg_page;

pub struct DocumentBuilder {
    document: PdfDocument,
    fonts: Fonts,
    grid: Grid,
    pages: Vec<Canvas>,
}

impl DocumentBuilder {
    #[must_use]
    pub fn new(title: &str, grid: Grid) -> Self {
        Self {
            document: PdfDocument::new(title),
            fonts: Fonts::new(),
            grid,
            pages: Vec::new(),
        }
    }

    pub fn add_image(&mut self, image: &RawImage) -> Result<Image, LayoutProblem> {
        let width_pixels =
            u16::try_from(image.width).map_err(|_overflow| LayoutProblem::ImageTooLarge)?;
        let height_pixels =
            u16::try_from(image.height).map_err(|_overflow| LayoutProblem::ImageTooLarge)?;
        if width_pixels == 0 || height_pixels == 0 {
            return Err(LayoutProblem::ImageEmpty);
        }
        Ok(Image {
            id: self.document.add_image(image),
            width_pixels,
            height_pixels,
        })
    }

    #[must_use]
    pub fn blank_page(&self) -> Canvas {
        Canvas::new(self.grid)
    }

    pub fn push_page(&mut self, canvas: Canvas) {
        self.pages.push(canvas);
    }

    #[must_use]
    pub fn pages(&self) -> &[Canvas] {
        &self.pages
    }

    #[must_use]
    pub fn svg_pages(&self) -> Vec<String> {
        self.pages.iter().map(svg_page).collect()
    }

    pub fn finish(mut self) -> Result<Vec<u8>, LayoutProblem> {
        let mut used_characters = UsedCharacters::new();
        let mut pdf_pages = Vec::with_capacity(self.pages.len());
        for canvas in &self.pages {
            let (operations, page_characters) = canvas.pdf_operations(&self.fonts);
            for (weight, characters) in page_characters {
                used_characters
                    .entry(weight)
                    .or_default()
                    .extend(characters);
            }
            pdf_pages.push(PdfPage::new(
                Mm(self.grid.page_width_mm),
                Mm(self.grid.page_height_mm),
                operations,
            ));
        }
        self.fonts
            .embed_subsets(&mut self.document, &used_characters)?;
        Ok(self
            .document
            .with_pages(pdf_pages)
            .save(&PdfSaveOptions::default(), &mut Vec::new()))
    }
}
