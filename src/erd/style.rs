//! Fully customizable ERD appearance. Every field is optional; values resolve
//! per field as: entity/relationship override → diagram-wide style → built-in default.
use crate::canvas::{
    Color, Endpoint, FontWeight, Routing, Shape, Style, TextAlign, TextVerticalAlign,
};
use anyhow::{Result, ensure};
use schemars::JsonSchema;
use serde::Deserialize;

/// How an entity body presents its columns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum BodyLayout {
    /// One text shape listing every column on its own line (default).
    #[default]
    Text,
    /// A grid of native cells per column: keys · name · type, with PK/FK badge fills.
    Table,
}

/// Width of the key column used when none is configured.
const DEFAULT_KEY_COLUMN_WIDTH: f64 = 56.0;
/// Narrowest name/type cell; native shapes cannot be smaller.
const MIN_CELL_WIDTH: f64 = 20.0;

/// Appearance and sizing of entity tables (header shape + body shape).
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntityStyle {
    /// Entity width in pixels (20..10000); default 300.
    pub width: Option<f64>,
    /// Header height in pixels (20..10000); default 50.
    pub header_height: Option<f64>,
    /// Height per body line (column or index) in pixels (4..1000); default 36.
    pub row_height: Option<f64>,
    /// Fixed body height (20..10000); overrides the row-based height.
    pub body_height: Option<f64>,
    /// Minimum body height (20..10000); default 40.
    pub min_body_height: Option<f64>,
    /// Shape of header and body; default rect.
    pub shape: Option<Shape>,
    /// General or scribbled (hand-drawn) look; default general.
    pub shape_style: Option<Style>,
    /// Border width for header and body (0..20); default 2.
    pub border_width: Option<f64>,
    pub header_fill_color: Option<Color>,
    /// Defaults to the header fill color.
    pub header_border_color: Option<Color>,
    pub header_text_color: Option<Color>,
    pub body_fill_color: Option<Color>,
    /// Defaults to the header fill color.
    pub body_border_color: Option<Color>,
    pub body_text_color: Option<Color>,
    /// Header font size (8..72); default 16.
    pub header_font_size: Option<f64>,
    /// Body font size (8..72); default 13.
    pub body_font_size: Option<f64>,
    /// Default bold.
    pub header_font_weight: Option<FontWeight>,
    /// Default normal.
    pub body_font_weight: Option<FontWeight>,
    /// Default center.
    pub header_text_align: Option<TextAlign>,
    /// Default center.
    pub header_vertical_align: Option<TextVerticalAlign>,
    /// Default left.
    pub body_text_align: Option<TextAlign>,
    /// Default top.
    pub body_vertical_align: Option<TextVerticalAlign>,
    /// Header padding [vertical, horizontal] (0..100 each); default [8, 12].
    pub header_padding: Option<[f64; 2]>,
    /// Body padding [vertical, horizontal] (0..100 each); default [8, 12].
    pub body_padding: Option<[f64; 2]>,
    /// `text` (default) or `table`: one row per column split into key, name and type cells.
    pub body_layout: Option<BodyLayout>,
    /// Table layout: width of the PK/FK key column (20..1000); default 56.
    pub key_column_width: Option<f64>,
    /// Table layout: width of the name column (20..10000); default half of what the key
    /// column leaves. The type column takes the remaining width.
    pub name_column_width: Option<f64>,
    /// Table layout: cell grid line color.
    pub grid_color: Option<Color>,
    /// Table layout: key cell fill for primary keys.
    pub primary_key_fill_color: Option<Color>,
    /// Table layout: key cell fill for foreign keys (when not also a primary key).
    pub foreign_key_fill_color: Option<Color>,
    /// Table layout: key cell text color.
    pub key_text_color: Option<Color>,
}

/// Appearance of relationship connectors.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelationshipStyle {
    pub stroke_color: Option<Color>,
    /// Line width (1..20); default 1.5.
    pub stroke_width: Option<f64>,
    /// Default orthogonal.
    pub routing: Option<Routing>,
    pub label_color: Option<Color>,
    /// Label font size (8..72); default 16.
    pub label_font_size: Option<f64>,
    /// Override the cardinality-derived start endpoint glyph.
    pub source_endpoint: Option<Endpoint>,
    /// Override the cardinality-derived end endpoint glyph.
    pub target_endpoint: Option<Endpoint>,
}

/// Spacing of the automatic entity layout.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ErdLayout {
    /// Top-left [x, y] of the auto-laid-out area; default [100, 100].
    pub origin: Option<[f64; 2]>,
    /// Gap between neighbouring entities in the same row/column (0..10000); default 80.
    pub sibling_gap: Option<f64>,
    /// Gap between successive rows (TB) or columns (LR) (0..10000); default 140.
    pub layer_gap: Option<f64>,
    /// Entities per row/column before wrapping (1..100); default 6.
    pub max_per_line: Option<usize>,
}

/// Concrete entity appearance after applying overrides and defaults.
#[derive(Debug, Clone)]
pub struct ResolvedEntityStyle {
    pub width: f64,
    pub header_height: f64,
    pub row_height: f64,
    pub body_height: Option<f64>,
    pub min_body_height: f64,
    pub shape: Shape,
    pub shape_style: Style,
    pub border_width: f64,
    pub header_fill: Color,
    pub header_border: Color,
    pub header_text: Color,
    pub body_fill: Color,
    pub body_border: Color,
    pub body_text: Color,
    pub header_font_size: f64,
    pub body_font_size: f64,
    pub header_font_weight: FontWeight,
    pub body_font_weight: FontWeight,
    pub header_text_align: TextAlign,
    pub header_vertical_align: TextVerticalAlign,
    pub body_text_align: TextAlign,
    pub body_vertical_align: TextVerticalAlign,
    pub header_padding: [f64; 2],
    pub body_padding: [f64; 2],
    pub body_layout: BodyLayout,
    pub key_column_width: f64,
    pub name_column_width: Option<f64>,
    pub grid_color: Color,
    pub primary_key_fill: Color,
    pub foreign_key_fill: Color,
    pub key_text: Color,
}

fn theme(light: &str, dark: &str) -> Color {
    Color::Theme {
        light: light.into(),
        dark: dark.into(),
    }
}

/// First value set at the most specific level.
fn pick<T: Clone>(specific: &Option<T>, general: &Option<T>) -> Option<T> {
    specific.clone().or_else(|| general.clone())
}

impl ResolvedEntityStyle {
    pub fn resolve(entity: Option<&EntityStyle>, diagram: Option<&EntityStyle>) -> Self {
        let none = EntityStyle::default();
        let (e, d) = (entity.unwrap_or(&none), diagram.unwrap_or(&none));
        let header_fill = pick(&e.header_fill_color, &d.header_fill_color)
            .unwrap_or_else(|| theme("#1e3a5f", "#0f172a"));
        Self {
            width: pick(&e.width, &d.width).unwrap_or(300.0),
            header_height: pick(&e.header_height, &d.header_height).unwrap_or(50.0),
            row_height: pick(&e.row_height, &d.row_height).unwrap_or(36.0),
            body_height: pick(&e.body_height, &d.body_height),
            min_body_height: pick(&e.min_body_height, &d.min_body_height).unwrap_or(40.0),
            shape: pick(&e.shape, &d.shape).unwrap_or(Shape::Rect),
            shape_style: pick(&e.shape_style, &d.shape_style).unwrap_or(Style::General),
            border_width: pick(&e.border_width, &d.border_width).unwrap_or(2.0),
            header_border: pick(&e.header_border_color, &d.header_border_color)
                .unwrap_or_else(|| header_fill.clone()),
            body_border: pick(&e.body_border_color, &d.body_border_color)
                .unwrap_or_else(|| header_fill.clone()),
            header_fill,
            header_text: pick(&e.header_text_color, &d.header_text_color)
                .unwrap_or_else(|| theme("#f8fafc", "#f1f5f9")),
            body_fill: pick(&e.body_fill_color, &d.body_fill_color)
                .unwrap_or_else(|| theme("#f0f4f8", "#1e293b")),
            body_text: pick(&e.body_text_color, &d.body_text_color)
                .unwrap_or_else(|| theme("#1e293b", "#cbd5e1")),
            header_font_size: pick(&e.header_font_size, &d.header_font_size).unwrap_or(16.0),
            body_font_size: pick(&e.body_font_size, &d.body_font_size).unwrap_or(13.0),
            header_font_weight: pick(&e.header_font_weight, &d.header_font_weight)
                .unwrap_or(FontWeight::Bold),
            body_font_weight: pick(&e.body_font_weight, &d.body_font_weight)
                .unwrap_or(FontWeight::Normal),
            header_text_align: pick(&e.header_text_align, &d.header_text_align)
                .unwrap_or(TextAlign::Center),
            header_vertical_align: pick(&e.header_vertical_align, &d.header_vertical_align)
                .unwrap_or(TextVerticalAlign::Center),
            body_text_align: pick(&e.body_text_align, &d.body_text_align)
                .unwrap_or(TextAlign::Left),
            body_vertical_align: pick(&e.body_vertical_align, &d.body_vertical_align)
                .unwrap_or(TextVerticalAlign::Top),
            header_padding: pick(&e.header_padding, &d.header_padding).unwrap_or([8.0, 12.0]),
            body_padding: pick(&e.body_padding, &d.body_padding).unwrap_or([8.0, 12.0]),
            body_layout: pick(&e.body_layout, &d.body_layout).unwrap_or_default(),
            key_column_width: pick(&e.key_column_width, &d.key_column_width)
                .unwrap_or(DEFAULT_KEY_COLUMN_WIDTH),
            name_column_width: pick(&e.name_column_width, &d.name_column_width),
            grid_color: pick(&e.grid_color, &d.grid_color)
                .unwrap_or_else(|| theme("#cbd5e1", "#334155")),
            primary_key_fill: pick(&e.primary_key_fill_color, &d.primary_key_fill_color)
                .unwrap_or_else(|| theme("#dbeafe", "#1e3a8a")),
            foreign_key_fill: pick(&e.foreign_key_fill_color, &d.foreign_key_fill_color)
                .unwrap_or_else(|| theme("#dcfce7", "#14532d")),
            key_text: pick(&e.key_text_color, &d.key_text_color)
                .unwrap_or_else(|| theme("#1e3a5f", "#e2e8f0")),
        }
    }

    /// Table layout widths [key, name, type]; every cell keeps the native minimum width.
    pub fn table_column_widths(&self) -> Result<[f64; 3]> {
        let key = self.key_column_width;
        let name = self.name_column_width.unwrap_or((self.width - key) / 2.0);
        let rest = self.width - key - name;
        ensure!(
            name >= MIN_CELL_WIDTH && rest >= MIN_CELL_WIDTH,
            "Table layout needs width ≥ keyColumnWidth + nameColumnWidth + {MIN_CELL_WIDTH} \
             (width {}, keyColumnWidth {key}, nameColumnWidth {name})",
            self.width
        );
        Ok([key, name, rest])
    }

    /// Body height from its line count unless a fixed height was requested.
    pub fn body_height_for(&self, lines: usize) -> f64 {
        self.body_height
            .unwrap_or_else(|| f64::max(self.min_body_height, lines as f64 * self.row_height))
    }
}

/// Merge a relationship's own style over the diagram-wide relationship style.
pub fn resolve_relationship(
    own: Option<&RelationshipStyle>,
    diagram: Option<&RelationshipStyle>,
) -> RelationshipStyle {
    let none = RelationshipStyle::default();
    let (r, d) = (own.unwrap_or(&none), diagram.unwrap_or(&none));
    RelationshipStyle {
        stroke_color: pick(&r.stroke_color, &d.stroke_color),
        stroke_width: pick(&r.stroke_width, &d.stroke_width).or(Some(1.5)),
        routing: pick(&r.routing, &d.routing),
        label_color: pick(&r.label_color, &d.label_color),
        label_font_size: pick(&r.label_font_size, &d.label_font_size),
        source_endpoint: pick(&r.source_endpoint, &d.source_endpoint),
        target_endpoint: pick(&r.target_endpoint, &d.target_endpoint),
    }
}

fn in_range(value: Option<f64>, range: std::ops::RangeInclusive<f64>, name: &str) -> Result<()> {
    if let Some(v) = value {
        ensure!(
            v.is_finite() && range.contains(&v),
            "{name} must be {}..{}",
            range.start(),
            range.end()
        );
    }
    Ok(())
}

impl EntityStyle {
    /// Checks ERD-specific sizes; colors, fonts and paddings are checked by canvas validation.
    pub fn validate(&self) -> Result<()> {
        in_range(self.width, 20.0..=10_000.0, "width")?;
        in_range(self.header_height, 20.0..=10_000.0, "headerHeight")?;
        in_range(self.row_height, 4.0..=1_000.0, "rowHeight")?;
        in_range(self.body_height, 20.0..=10_000.0, "bodyHeight")?;
        in_range(self.min_body_height, 20.0..=10_000.0, "minBodyHeight")?;
        in_range(
            self.key_column_width,
            MIN_CELL_WIDTH..=1_000.0,
            "keyColumnWidth",
        )?;
        in_range(
            self.name_column_width,
            MIN_CELL_WIDTH..=10_000.0,
            "nameColumnWidth",
        )
    }
}

impl ErdLayout {
    pub fn validate(&self) -> Result<()> {
        if let Some(origin) = self.origin {
            ensure!(
                origin
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= 1_000_000.0),
                "layout.origin must be finite and within ±1000000"
            );
        }
        in_range(self.sibling_gap, 0.0..=10_000.0, "layout.siblingGap")?;
        in_range(self.layer_gap, 0.0..=10_000.0, "layout.layerGap")?;
        if let Some(count) = self.max_per_line {
            ensure!(
                (1..=100).contains(&count),
                "layout.maxPerLine must be 1..100"
            );
        }
        Ok(())
    }
}
