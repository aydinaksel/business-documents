use std::collections::{BTreeMap, BTreeSet};

use printpdf::{
    Color, LinePoint, Mm, Op, PaintMode, Point, Polygon, PolygonRing, Pt, Rgb, TextItem,
    WindingOrder, XObjectId, XObjectTransform,
};

use crate::element_id::ElementId;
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

    pub(crate) fn hex(self) -> String {
        format!("#{0:02x}{0:02x}{0:02x}", self.0)
    }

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

#[derive(Clone, Debug)]
pub(crate) enum Shape {
    Text {
        text: String,
        placement: Placement,
        baseline_step: u16,
        style: TextStyle,
    },
    Cell {
        area: Area,
        style: CellStyle,
    },
    Image {
        image: Image,
        bounds: Area,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Mark {
    pub(crate) id: ElementId,
    pub(crate) shape: Shape,
}

#[derive(Clone, Debug)]
pub struct Canvas {
    grid: Grid,
    marks: Vec<Mark>,
}

impl Canvas {
    pub(crate) fn new(grid: Grid) -> Self {
        Self {
            grid,
            marks: Vec::new(),
        }
    }

    pub(crate) fn marks(&self) -> &[Mark] {
        &self.marks
    }

    #[must_use]
    pub fn grid(&self) -> Grid {
        self.grid
    }

    pub fn text(
        &mut self,
        id: ElementId,
        text: &str,
        placement: Placement,
        baseline_step: u16,
        style: TextStyle,
    ) {
        if text.is_empty() {
            return;
        }
        self.push(
            id,
            Shape::Text {
                text: text.to_string(),
                placement,
                baseline_step,
                style,
            },
        );
    }

    pub fn cell(&mut self, id: ElementId, area: Area, style: CellStyle) {
        self.push(id, Shape::Cell { area, style });
    }

    pub fn image(&mut self, id: ElementId, image: &Image, bounds: Area) {
        self.push(
            id,
            Shape::Image {
                image: image.clone(),
                bounds,
            },
        );
    }

    fn push(&mut self, id: ElementId, shape: Shape) {
        self.marks.push(Mark { id, shape });
    }

    pub(crate) fn pdf_operations(&self, fonts: &Fonts) -> (Vec<Op>, UsedCharacters) {
        let mut operations = Vec::new();
        let mut used_characters = UsedCharacters::new();
        for mark in &self.marks {
            match &mark.shape {
                Shape::Text {
                    text,
                    placement,
                    baseline_step,
                    style,
                } => {
                    used_characters
                        .entry(style.weight)
                        .or_default()
                        .extend(text.chars());
                    operations.extend(self.text_operations(
                        fonts,
                        text,
                        *placement,
                        *baseline_step,
                        *style,
                    ));
                }
                Shape::Cell { area, style } => {
                    operations.extend(self.cell_operations(*area, *style));
                }
                Shape::Image { image, bounds } => {
                    operations.push(self.image_operation(image, *bounds));
                }
            }
        }
        (operations, used_characters)
    }

    pub(crate) fn text_start_x_mm(&self, text: &str, placement: Placement, size_mm: f32) -> f32 {
        let text_width_mm = text_width_mm(text, size_mm);
        match placement {
            Placement::StartAt { column } => self.grid.x_mm(column),
            Placement::EndAt { column } => self.grid.x_mm(column) - text_width_mm,
            Placement::CenteredIn {
                first_column,
                columns,
            } => {
                let center_x_mm = self.grid.x_mm(first_column) + self.grid.width_mm(columns) / 2.0;
                center_x_mm - text_width_mm / 2.0
            }
        }
    }

    fn text_operations(
        &self,
        fonts: &Fonts,
        text: &str,
        placement: Placement,
        baseline_step: u16,
        style: TextStyle,
    ) -> [Op; 7] {
        let start_x_mm = self.text_start_x_mm(text, placement, style.size_mm);
        let baseline_y_mm = self.grid.page_height_mm - self.grid.y_from_top_mm(baseline_step);
        let size = Pt(style.size_mm * POINTS_PER_MILLIMETRE);
        [
            Op::StartTextSection,
            Op::SetFillColor {
                col: style.shade.color(),
            },
            Op::SetFont {
                font: fonts.handle(style.weight),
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
        ]
    }

    fn cell_operations(&self, area: Area, style: CellStyle) -> Vec<Op> {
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
        let mut operations = Vec::new();
        let mode = match style.fill {
            Some(fill) => {
                operations.push(Op::SetFillColor { col: fill.color() });
                PaintMode::FillStroke
            }
            None => PaintMode::Stroke,
        };
        operations.extend([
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
        operations
    }

    pub(crate) fn image_size_mm(&self, image: &Image, bounds: Area) -> (f32, f32) {
        let natural_width_mm = millimetres_at_print_resolution(image.width_pixels);
        let natural_height_mm = millimetres_at_print_resolution(image.height_pixels);
        let scale = self.image_scale(image, bounds);
        (natural_width_mm * scale, natural_height_mm * scale)
    }

    fn image_scale(&self, image: &Image, bounds: Area) -> f32 {
        let natural_width_mm = millimetres_at_print_resolution(image.width_pixels);
        let natural_height_mm = millimetres_at_print_resolution(image.height_pixels);
        (self.grid.width_mm(bounds.columns) / natural_width_mm)
            .min(self.grid.height_mm(bounds.steps) / natural_height_mm)
    }

    fn image_operation(&self, image: &Image, bounds: Area) -> Op {
        let scale = self.image_scale(image, bounds);
        let (_, drawn_height_mm) = self.image_size_mm(image, bounds);
        let left_mm = self.grid.x_mm(bounds.first_column);
        let bottom_mm =
            self.grid.page_height_mm - self.grid.y_from_top_mm(bounds.first_step) - drawn_height_mm;
        Op::UseXobject {
            id: image.id.clone(),
            transform: XObjectTransform {
                translate_x: Some(Pt(left_mm * POINTS_PER_MILLIMETRE)),
                translate_y: Some(Pt(bottom_mm * POINTS_PER_MILLIMETRE)),
                rotate: None,
                scale_x: Some(scale),
                scale_y: Some(scale),
                dpi: Some(IMAGE_DOTS_PER_INCH),
            },
        }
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
