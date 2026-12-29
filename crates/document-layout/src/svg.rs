use crate::canvas::{Canvas, CellStyle, Mark, Placement, Shade, Shape, TextStyle};
use crate::fonts::Weight;
use crate::grid::Area;

const FONT_FAMILY: &str = "Liberation Mono";
const PLACEHOLDER_STROKE: Shade = Shade(140);
const PLACEHOLDER_STROKE_WIDTH_MM: f32 = 0.2;
const PLACEHOLDER_DASH_MM: f32 = 1.0;

pub(crate) fn svg_page(canvas: &Canvas) -> String {
    let grid = canvas.grid();
    let width = millimetres(grid.page_width_mm);
    let height = millimetres(grid.page_height_mm);
    let mut svg = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <svg xmlns=\"http://www.w3.org/2000/svg\" \
         xmlns:inkscape=\"http://www.inkscape.org/namespaces/inkscape\" \
         width=\"{width}mm\" height=\"{height}mm\" viewBox=\"0 0 {width} {height}\">\n\
         <desc id=\"layout\">{{\"page_width_mm\": {width}, \"page_height_mm\": {height}, \
         \"origin_mm\": [{}, {}], \"column_width_mm\": {}, \"step_height_mm\": {}}}</desc>\n",
        millimetres(grid.origin_x_mm),
        millimetres(grid.origin_y_mm),
        millimetres(grid.column_width_mm),
        millimetres(grid.step_height_mm),
    );
    for mark in canvas.marks() {
        svg.push_str(&element(canvas, mark));
        svg.push('\n');
    }
    svg.push_str("</svg>\n");
    svg
}

fn element(canvas: &Canvas, mark: &Mark) -> String {
    let id = mark.id.as_str();
    let identity = format!("id=\"{id}\" inkscape:label=\"{id}\"");
    match &mark.shape {
        Shape::Text {
            text,
            placement,
            baseline_step,
            style,
        } => text_element(canvas, &identity, text, *placement, *baseline_step, *style),
        Shape::Cell { area, style } => cell_element(canvas, &identity, *area, *style),
        Shape::Image { image, bounds } => {
            let grid = canvas.grid();
            let (width_mm, height_mm) = canvas.image_size_mm(image, *bounds);
            format!(
                "<rect {identity} x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" \
                 style=\"fill:none;stroke:{};stroke-width:{};stroke-dasharray:{dash},{dash}\"/>",
                millimetres(grid.x_mm(bounds.first_column)),
                millimetres(grid.y_from_top_mm(bounds.first_step)),
                millimetres(width_mm),
                millimetres(height_mm),
                PLACEHOLDER_STROKE.hex(),
                millimetres(PLACEHOLDER_STROKE_WIDTH_MM),
                dash = millimetres(PLACEHOLDER_DASH_MM),
            )
        }
    }
}

fn text_element(
    canvas: &Canvas,
    identity: &str,
    text: &str,
    placement: Placement,
    baseline_step: u16,
    style: TextStyle,
) -> String {
    let grid = canvas.grid();
    let (x_mm, anchor) = match placement {
        Placement::StartAt { column } => (grid.x_mm(column), "start"),
        Placement::EndAt { column } => (grid.x_mm(column), "end"),
        Placement::CenteredIn {
            first_column,
            columns,
        } => (
            grid.x_mm(first_column) + grid.width_mm(columns) / 2.0,
            "middle",
        ),
    };
    let weight = match style.weight {
        Weight::Regular => "normal",
        Weight::Bold => "bold",
    };
    format!(
        "<text {identity} x=\"{}\" y=\"{}\" style=\"font-family:'{FONT_FAMILY}';font-size:{}px;\
         font-weight:{weight};fill:{};text-anchor:{anchor};white-space:pre\">{}</text>",
        millimetres(x_mm),
        millimetres(grid.y_from_top_mm(baseline_step)),
        millimetres(style.size_mm),
        style.shade.hex(),
        escaped(text),
    )
}

fn cell_element(canvas: &Canvas, identity: &str, area: Area, style: CellStyle) -> String {
    let grid = canvas.grid();
    let fill = style.fill.map_or_else(|| "none".to_string(), Shade::hex);
    format!(
        "<rect {identity} x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" \
         style=\"fill:{fill};stroke:{};stroke-width:{}\"/>",
        millimetres(grid.x_mm(area.first_column)),
        millimetres(grid.y_from_top_mm(area.first_step)),
        millimetres(grid.width_mm(area.columns)),
        millimetres(grid.height_mm(area.steps)),
        style.border.hex(),
        millimetres(style.border_width_mm),
    )
}

fn millimetres(value: f32) -> String {
    let fixed = format!("{value:.3}");
    let trimmed = fixed.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn escaped(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&apos;".to_string(),
            other => other.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{escaped, millimetres};

    #[test]
    fn millimetres_drop_float_noise_and_trailing_zeros() {
        assert_eq!(millimetres(20.400_002), "20.4");
        assert_eq!(millimetres(15.0), "15");
        assert_eq!(millimetres(0.2), "0.2");
        assert_eq!(millimetres(-0.000_1), "0");
    }

    #[test]
    fn text_is_escaped_for_xml() {
        assert_eq!(
            escaped("A & B <C> \"D\""),
            "A &amp; B &lt;C&gt; &quot;D&quot;"
        );
    }
}
