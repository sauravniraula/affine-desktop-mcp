//! Table body layout: every column becomes one row of native cells
//! (keys · name · type) with grid lines and PK/FK badge fills; composite
//! indexes follow as rows whose name cell spans the name and type columns.
//!
//! Cell IDs stay short so they fit the 128-byte element ID limit:
//! `<entity>-c<row>k|n|t` for columns and `<entity>-i<row>k|n` for indexes.
use super::style::ResolvedEntityStyle;
use super::{Column, Entity, Index, column_tags, type_text};
use crate::canvas::{Color, FontWeight, Node, TextAlign, TextVerticalAlign};
use anyhow::Result;

/// Grid line width of every cell.
const GRID_WIDTH: f64 = 1.0;
/// Cell padding [vertical, horizontal]; text is vertically centered.
const CELL_PADDING: [f64; 2] = [0.0, 8.0];

/// Rows in a table body: one per column, then one per index.
pub(super) fn row_count(entity: &Entity) -> usize {
    entity.columns.len() + entity.indexes.len()
}

/// One cell's content and look; geometry comes from its row and column.
struct Cell {
    suffix: String,
    text: String,
    left: f64,
    width: f64,
    fill: Color,
    text_color: Color,
    align: TextAlign,
    weight: FontWeight,
}

/// Where the table is drawn and how it looks.
struct Table<'a> {
    entity_id: &'a str,
    style: &'a ResolvedEntityStyle,
    origin: [f64; 2],
    widths: [f64; 3],
}

impl Table<'_> {
    fn node(&self, row: usize, cell: Cell) -> Node {
        let style = self.style;
        Node {
            id: format!("{}-{}", self.entity_id, cell.suffix),
            text: cell.text,
            shape: crate::canvas::Shape::Rect,
            position: Some([
                self.origin[0] + cell.left,
                self.origin[1] + row as f64 * style.row_height,
            ]),
            size: Some([cell.width, style.row_height]),
            style: style.shape_style,
            fill_color: Some(cell.fill),
            stroke_color: Some(style.grid_color.clone()),
            text_color: Some(cell.text_color),
            font_size: Some(style.body_font_size),
            font_weight: cell.weight,
            text_align: cell.align,
            text_vertical_align: TextVerticalAlign::Center,
            text_padding: Some(CELL_PADDING),
            stroke_width: Some(GRID_WIDTH),
        }
    }

    fn key_cell(&self, suffix: String, text: String, fill: Color) -> Cell {
        Cell {
            suffix,
            text,
            left: 0.0,
            width: self.widths[0],
            fill,
            text_color: self.style.key_text.clone(),
            align: TextAlign::Center,
            weight: FontWeight::Bold,
        }
    }

    fn text_cell(&self, suffix: String, text: String, span: [f64; 2]) -> Cell {
        Cell {
            suffix,
            text,
            left: span[0],
            width: span[1],
            fill: self.style.body_fill.clone(),
            text_color: self.style.body_text.clone(),
            align: self.style.body_text_align,
            weight: self.style.body_font_weight,
        }
    }

    fn column_row(&self, row: usize, column: &Column) -> [Node; 3] {
        let [key, name, kind] = self.widths;
        let fill = if column.primary_key {
            self.style.primary_key_fill.clone()
        } else if column.foreign_key {
            self.style.foreign_key_fill.clone()
        } else {
            self.style.body_fill.clone()
        };
        let tags = column_tags(column).join(" ");
        [
            self.node(row, self.key_cell(format!("c{row}k"), tags, fill)),
            self.node(
                row,
                self.text_cell(format!("c{row}n"), column.name.clone(), [key, name]),
            ),
            self.node(
                row,
                self.text_cell(format!("c{row}t"), type_text(column), [key + name, kind]),
            ),
        ]
    }

    fn index_row(&self, row: usize, position: usize, index: &Index) -> [Node; 2] {
        let [key, name, kind] = self.widths;
        let tag = if index.unique { "UQ" } else { "IX" };
        let text = format!("{} ({})", index.name, index.columns.join(", "));
        [
            self.node(
                row,
                self.key_cell(
                    format!("i{position}k"),
                    tag.into(),
                    self.style.body_fill.clone(),
                ),
            ),
            self.node(
                row,
                self.text_cell(format!("i{position}n"), text, [key, name + kind]),
            ),
        ]
    }
}

/// Cell shapes of an entity body whose top-left corner is `origin`.
/// They are drawn above the (empty) body shape, which connectors still bind to.
pub(super) fn cells(
    entity: &Entity,
    style: &ResolvedEntityStyle,
    origin: [f64; 2],
) -> Result<Vec<Node>> {
    let table = Table {
        entity_id: &entity.id,
        style,
        origin,
        widths: style.table_column_widths()?,
    };
    let columns = entity
        .columns
        .iter()
        .enumerate()
        .flat_map(|(row, column)| table.column_row(row, column));
    let first_index_row = entity.columns.len();
    let indexes = entity
        .indexes
        .iter()
        .enumerate()
        .flat_map(|(position, index)| table.index_row(first_index_row + position, position, index));
    Ok(columns.chain(indexes).collect())
}

#[cfg(test)]
mod tests;
