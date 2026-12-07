use std::collections::{BTreeMap, BTreeSet};

use printpdf::{
    Color, LinePoint, Mm, Op, PaintMode, Point, Polygon, PolygonRing, Pt, Rgb, TextItem,
    WindingOrder, XObjectId, XObjectTransform,
};

use crate::fonts::{CHARACTER_ADVANCE_FRACTION, Fonts, Weight};
use crate::grid::{Area, Grid};

const POINTS_PER_MILLIMETRE: f32 = 72.0 / 25.4;
const IMAGE_DOTS_PER_INCH: f32 = 300.0;
const MILLIMETRES_PER_INCH: f32 = 25.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shade(pub u8);

impl Shade {
    pub const BLACK: Self = Self(0);
    pub const WHITE: Self = Self(255);

    fn color(self) -> Color {
        let intensity = f32::from(self.0) / 255.0;
        Color::Rgb(Rgb {
            r: intensity,
            g: intensity,
            b: intensity,
            icc_profile: None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub weight: Weight,
    pub size_mm: f32,
    pub shade: Shade,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellStyle {
    pub fill: Option<Shade>,
    pub border: Shade,
    pub border_width_mm: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    StartAt { column: u16 },
    EndAt { column: u16 },
    CenteredIn { first_column: u16, columns: u16 },
}

#[derive(Clone, Debug)]
pub struct Image {
    pub(crate) id: XObjectId,
    pub(crate) width_pixels: u16,
    pub(crate) height_pixels: u16,
}

pub(crate) type UsedCharacters = BTreeMap<Weight, BTreeSet<char>>;

pub struct Canvas {
    grid: Grid,
    fonts: Fonts,
    operations: Vec<Op>,
    used_characters: UsedCharacters,
}

impl Canvas {
    pub(crate) fn new(grid: Grid, fonts: Fonts) -> Self {
        Self {
            grid,
            fonts,
            operations: Vec::new(),
            used_characters: UsedCharacters::new(),
        }
    }

    pub(crate) fn into_parts(self) -> (Vec<Op>, UsedCharacters) {
        (self.operations, self.used_characters)
    }

    #[must_use]
    pub fn grid(&self) -> Grid {
        self.grid
    }

    pub fn text(&mut self, text: &str, placement: Placement, baseline_step: u16, style: TextStyle) {
        if text.is_empty() {
            return;
        }
        self.used_characters
            .entry(style.weight)
            .or_default()
            .extend(text.chars());
        let text_width_mm = text_width_mm(text, style.size_mm);
        let start_x_mm = match placement {
            Placement::StartAt { column } => self.grid.x_mm(column),
            Placement::EndAt { column } => self.grid.x_mm(column) - text_width_mm,
            Placement::CenteredIn {
                first_column,
                columns,
            } => {
                let center_x_mm = self.grid.x_mm(first_column) + self.grid.width_mm(columns) / 2.0;
                center_x_mm - text_width_mm / 2.0
            }
        };
        let baseline_y_mm = self.grid.page_height_mm - self.grid.y_from_top_mm(baseline_step);
        let size = Pt(style.size_mm * POINTS_PER_MILLIMETRE);
        self.operations.extend([
            Op::StartTextSection,
            Op::SetFillColor {
                col: style.shade.color(),
            },
            Op::SetFont {
                font: self.fonts.handle(style.weight),
                size,
            },
            Op::SetLineHeight { lh: size },
            Op::SetTextCursor {
                pos: Point::new(Mm(start_x_mm), Mm(baseline_y_mm)),
            },
            Op::ShowText {
                items: vec![TextItem::Text(text.to_string())],
            },
            Op::EndTextSection,
        ]);
    }

    pub fn cell(&mut self, area: Area, style: CellStyle) {
        let left_mm = self.grid.x_mm(area.first_column);
        let right_mm = self.grid.x_mm(area.end_column());
        let top_mm = self.grid.page_height_mm - self.grid.y_from_top_mm(area.first_step);
        let bottom_mm = self.grid.page_height_mm - self.grid.y_from_top_mm(area.end_step());
        let corners = [
            (left_mm, bottom_mm),
            (right_mm, bottom_mm),
            (right_mm, top_mm),
            (left_mm, top_mm),
        ];
        let mode = match style.fill {
            Some(fill) => {
                self.operations.push(Op::SetFillColor { col: fill.color() });
                PaintMode::FillStroke
            }
            None => PaintMode::Stroke,
        };
        self.operations.extend([
            Op::SetOutlineColor {
                col: style.border.color(),
            },
            Op::SetOutlineThickness {
                pt: Pt(style.border_width_mm * POINTS_PER_MILLIMETRE),
            },
            Op::DrawPolygon {
                polygon: closed_polygon(&corners, mode),
            },
        ]);
    }

    pub fn image(&mut self, image: &Image, bounds: Area) {
        let natural_width_mm = millimetres_at_print_resolution(image.width_pixels);
        let natural_height_mm = millimetres_at_print_resolution(image.height_pixels);
        let scale = (self.grid.width_mm(bounds.columns) / natural_width_mm)
            .min(self.grid.height_mm(bounds.steps) / natural_height_mm);
        let drawn_height_mm = natural_height_mm * scale;
        let left_mm = self.grid.x_mm(bounds.first_column);
        let bottom_mm =
            self.grid.page_height_mm - self.grid.y_from_top_mm(bounds.first_step) - drawn_height_mm;
        self.operations.push(Op::UseXobject {
            id: image.id.clone(),
            transform: XObjectTransform {
                translate_x: Some(Pt(left_mm * POINTS_PER_MILLIMETRE)),
                translate_y: Some(Pt(bottom_mm * POINTS_PER_MILLIMETRE)),
                rotate: None,
                scale_x: Some(scale),
                scale_y: Some(scale),
                dpi: Some(IMAGE_DOTS_PER_INCH),
            },
        });
    }
}

fn closed_polygon(corners_mm: &[(f32, f32)], mode: PaintMode) -> Polygon {
    let points = corners_mm
        .iter()
        .map(|&(x_mm, y_mm)| LinePoint {
            p: Point::new(Mm(x_mm), Mm(y_mm)),
            bezier: false,
        })
        .collect();
    Polygon {
        rings: vec![PolygonRing { points }],
        mode,
        winding_order: WindingOrder::NonZero,
    }
}

fn millimetres_at_print_resolution(pixels: u16) -> f32 {
    f32::from(pixels) / IMAGE_DOTS_PER_INCH * MILLIMETRES_PER_INCH
}

#[must_use]
pub fn text_width_mm(text: &str, size_mm: f32) -> f32 {
    let characters = u16::try_from(text.chars().count()).map_or(f32::from(u16::MAX), f32::from);
    characters * CHARACTER_ADVANCE_FRACTION * size_mm
}
