mod canvas;
mod document;
mod element_id;
mod fonts;
mod grid;
mod svg;
mod text;

use std::fmt;

pub use canvas::{Canvas, CellStyle, Image, Placement, Shade, TextStyle, text_width_mm};
pub use document::DocumentBuilder;
pub use element_id::ElementId;
pub use fonts::{CHARACTER_ADVANCE_FRACTION, Weight, font_draws};
pub use grid::{Area, Grid};
pub use printpdf::RawImage;
pub use text::{FittedLine, FittedParagraph, LineText, TextProblem, WrappedText};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutProblem {
    FontUnreadable(&'static str),
    ImageTooLarge,
    ImageEmpty,
}

impl fmt::Display for LayoutProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FontUnreadable(font) => {
                write!(formatter, "the embedded font {font} is unreadable")
            }
            Self::ImageTooLarge => {
                write!(formatter, "the image is wider or taller than 65,535 pixels")
            }
            Self::ImageEmpty => write!(formatter, "the image has no pixels"),
        }
    }
}

impl std::error::Error for LayoutProblem {}
