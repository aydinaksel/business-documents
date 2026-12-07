use printpdf::{Mm, PdfDocument, PdfPage, PdfSaveOptions, RawImage};

use crate::LayoutProblem;
use crate::canvas::{Canvas, Image, UsedCharacters};
use crate::fonts::Fonts;
use crate::grid::Grid;

pub struct DocumentBuilder {
    document: PdfDocument,
    fonts: Fonts,
    grid: Grid,
    pages: Vec<PdfPage>,
    used_characters: UsedCharacters,
}

impl DocumentBuilder {
    #[must_use]
    pub fn new(title: &str, grid: Grid) -> Self {
        Self {
            document: PdfDocument::new(title),
            fonts: Fonts::new(),
            grid,
            pages: Vec::new(),
            used_characters: UsedCharacters::new(),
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
        Canvas::new(self.grid, self.fonts.clone())
    }

    pub fn push_page(&mut self, canvas: Canvas) {
        let (operations, used_characters) = canvas.into_parts();
        for (weight, characters) in used_characters {
            self.used_characters
                .entry(weight)
                .or_default()
                .extend(characters);
        }
        self.pages.push(PdfPage::new(
            Mm(self.grid.page_width_mm),
            Mm(self.grid.page_height_mm),
            operations,
        ));
    }

    pub fn finish(mut self) -> Result<Vec<u8>, LayoutProblem> {
        self.fonts
            .embed_subsets(&mut self.document, &self.used_characters)?;
        Ok(self
            .document
            .with_pages(self.pages)
            .save(&PdfSaveOptions::default(), &mut Vec::new()))
    }
}
