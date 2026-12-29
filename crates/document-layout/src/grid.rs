#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub page_width_mm: f32,
    pub page_height_mm: f32,
    pub origin_x_mm: f32,
    pub origin_y_mm: f32,
    pub column_width_mm: f32,
    pub step_height_mm: f32,
}

impl Grid {
    pub const A4_PORTRAIT: Self = Self {
        page_width_mm: 210.0,
        page_height_mm: 297.0,
        origin_x_mm: 15.0,
        origin_y_mm: 12.0,
        column_width_mm: 1.8,
        step_height_mm: 2.25,
    };

    pub const A4_LANDSCAPE: Self = Self {
        page_width_mm: 297.0,
        page_height_mm: 210.0,
        origin_x_mm: 15.0,
        origin_y_mm: 12.0,
        column_width_mm: 1.8,
        step_height_mm: 2.25,
    };

    #[must_use]
    pub fn x_mm(&self, column: u16) -> f32 {
        self.origin_x_mm + f32::from(column) * self.column_width_mm
    }

    #[must_use]
    pub fn y_from_top_mm(&self, step: u16) -> f32 {
        self.origin_y_mm + f32::from(step) * self.step_height_mm
    }

    #[must_use]
    pub fn width_mm(&self, columns: u16) -> f32 {
        f32::from(columns) * self.column_width_mm
    }

    #[must_use]
    pub fn height_mm(&self, steps: u16) -> f32 {
        f32::from(steps) * self.step_height_mm
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub first_column: u16,
    pub columns: u16,
    pub first_step: u16,
    pub steps: u16,
}

impl Area {
    #[must_use]
    pub const fn new(first_column: u16, columns: u16, first_step: u16, steps: u16) -> Self {
        Self {
            first_column,
            columns,
            first_step,
            steps,
        }
    }

    #[must_use]
    pub const fn end_column(&self) -> u16 {
        self.first_column.saturating_add(self.columns)
    }

    #[must_use]
    pub const fn end_step(&self) -> u16 {
        self.first_step.saturating_add(self.steps)
    }
}
