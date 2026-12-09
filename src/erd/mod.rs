//! High-level ERD tool: entities with columns → native AFFiNE shapes + connectors.
//! Builds a `CreateDiagram` internally so layout, upsert and storage are reused.
mod style;
mod table_body;

use crate::canvas::{Anchor, CreateDiagram, Direction, Edge, Endpoint, Node, Routing};
use anyhow::{Result, ensure};
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
pub use style::{BodyLayout, EntityStyle, ErdLayout, RelationshipStyle};
use style::{ResolvedEntityStyle, resolve_relationship};

/// A single column inside an ERD entity.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Column {
    /// Column name shown in the entity body.
    pub name: String,
    /// SQL type or any short descriptor (e.g. "UUID", "VARCHAR(255)").
    pub data_type: String,
    /// Primary key; rendered with a "PK" tag.
    #[serde(default)]
    pub primary_key: bool,
    /// Foreign key; rendered with an "FK" tag.
    #[serde(default)]
    pub foreign_key: bool,
    /// Single-column unique constraint; rendered with a "UQ" tag.
    #[serde(default)]
    pub unique: bool,
    /// Single-column (non-unique) index; rendered with an "IX" tag.
    #[serde(default)]
    pub indexed: bool,
    /// Nullable; the type is suffixed with "?".
    #[serde(default)]
    pub nullable: bool,
    /// Auto-increment / identity; rendered as "AI" after the type.
    #[serde(default)]
    pub auto_increment: bool,
    /// Default value expression, rendered as "= <value>" (max 100 bytes).
    pub default_value: Option<String>,
}

/// A (possibly composite) index or unique constraint on an entity.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Index {
    /// Index name, e.g. "idx_orders_user_created" (1..200 bytes).
    pub name: String,
    /// Column names in index order; each must exist in the entity.
    pub columns: Vec<String>,
    /// Unique index/constraint ("UQ") instead of a plain index ("IX").
    #[serde(default)]
    pub unique: bool,
}

/// An entity (table) in the ERD.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entity {
    /// Stable ID (max 120 chars); shapes are `<id>-header` and `<id>-body`.
    pub id: String,
    /// Table / entity name shown in the header.
    pub name: String,
    /// Columns in display order.
    #[serde(default)]
    pub columns: Vec<Column>,
    /// Indexes listed below the columns, after a separator line.
    #[serde(default)]
    pub indexes: Vec<Index>,
    /// Optional explicit [x, y] of the entity's top-left corner; auto-layout otherwise.
    pub position: Option<[f64; 2]>,
    /// Per-entity overrides of the diagram-wide `style`.
    pub style: Option<EntityStyle>,
}

/// Cardinality at one end of a relationship.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum Cardinality {
    /// Exactly one (mandatory).
    One,
    /// Zero or one (optional).
    ZeroOrOne,
    /// One or more (mandatory many).
    OneOrMore,
    /// Zero or more (optional many).
    #[default]
    ZeroOrMore,
}

impl Cardinality {
    /// Text shown in the connector label.
    fn label(self) -> &'static str {
        match self {
            Self::One => "1",
            Self::ZeroOrOne => "0..1",
            Self::OneOrMore => "1..*",
            Self::ZeroOrMore => "0..*",
        }
    }

    /// Closest native glyph (no crow's foot in BlockSuite):
    /// None ≈ exactly one, Circle ≈ optional one, Arrow ≈ many.
    fn endpoint(self) -> Endpoint {
        match self {
            Self::One => Endpoint::None,
            Self::ZeroOrOne => Endpoint::Circle,
            Self::OneOrMore | Self::ZeroOrMore => Endpoint::Arrow,
        }
    }
}

/// A relationship between two entities.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Relationship {
    /// Stable connector ID; must not collide with `<entity>-header`/`<entity>-body`.
    pub id: String,
    /// Source (parent) entity ID.
    pub source: String,
    /// Target (child) entity ID; may equal source for self-references.
    pub target: String,
    /// Cardinality at the source end; defaults to zeroOrMore.
    #[serde(default)]
    pub source_cardinality: Cardinality,
    /// Cardinality at the target end; defaults to zeroOrMore.
    #[serde(default)]
    pub target_cardinality: Cardinality,
    /// Optional verb shown above the cardinality text (e.g. "places").
    #[serde(default)]
    pub label: String,
    /// Dashed line, e.g. for optional or non-identifying relationships.
    #[serde(default)]
    pub dashed: bool,
    /// Side of the source entity body to attach to; defaults to the side facing the target.
    pub source_anchor: Option<Anchor>,
    /// Side of the target entity body to attach to; defaults to the side facing the source.
    pub target_anchor: Option<Anchor>,
    /// Per-relationship overrides of the diagram-wide `relationshipStyle`.
    pub style: Option<RelationshipStyle>,
}

/// Create a full ERD as native AFFiNE editable shapes and connectors.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateErd {
    pub workspace_id: String,
    pub title: String,
    /// Stable document ID for safe retries; conflicts never overwrite an existing doc.
    pub document_id: Option<String>,
    /// 1..100 entities.
    pub entities: Vec<Entity>,
    #[serde(default)]
    pub relationships: Vec<Relationship>,
    /// TB (parents above children, default) or LR (parents left of children).
    #[serde(default)]
    pub direction: Direction,
    /// Diagram-wide entity appearance and sizes; each entity may override any field.
    pub style: Option<EntityStyle>,
    /// Diagram-wide connector appearance; each relationship may override any field.
    pub relationship_style: Option<RelationshipStyle>,
    /// Spacing of the automatic layout.
    pub layout: Option<ErdLayout>,
}

/// Separator drawn between columns and indexes in the body.
const INDEX_SEPARATOR: &str = "────────";
/// Shape limit for one ERD; table bodies emit one shape per cell.
const MAX_ERD_SHAPES: usize = 5_000;

/// PK/FK/UQ/IX tags of a column, in display order.
fn column_tags(col: &Column) -> Vec<&'static str> {
    [
        (col.primary_key, "PK"),
        (col.foreign_key, "FK"),
        (col.unique, "UQ"),
        (col.indexed, "IX"),
    ]
    .into_iter()
    .filter_map(|(on, tag)| on.then_some(tag))
    .collect()
}

/// Type with its "?" (nullable), " AI" (auto-increment) and " = default" suffixes.
fn type_text(col: &Column) -> String {
    let mut text = col.data_type.clone();
    if col.nullable {
        text.push('?');
    }
    if col.auto_increment {
        text.push_str(" AI");
    }
    if let Some(default) = &col.default_value {
        text.push_str(" = ");
        text.push_str(default);
    }
    text
}

fn column_line(col: &Column) -> String {
    let tags = column_tags(col);
    let name = if tags.is_empty() {
        col.name.clone()
    } else {
        format!("{} {}", tags.join(","), col.name)
    };
    format!("{name}  {}", type_text(col))
}

fn index_line(index: &Index) -> String {
    let kind = if index.unique { "UQ" } else { "IX" };
    format!("{kind} {} ({})", index.name, index.columns.join(", "))
}

/// Body text lines: columns, then a separator and the indexes when present.
fn body_lines(entity: &Entity) -> Vec<String> {
    let mut lines: Vec<String> = entity.columns.iter().map(column_line).collect();
    if !entity.indexes.is_empty() {
        lines.push(INDEX_SEPARATOR.into());
        lines.extend(entity.indexes.iter().map(index_line));
    }
    lines
}

/// Longest parent chain per entity (source above/left of target). Cycles and
/// self-references are tolerated because ranks are capped at the entity count.
fn entity_ranks(count: usize, links: &[(usize, usize)]) -> Vec<usize> {
    let mut ranks = vec![0usize; count];
    let limit = count.saturating_sub(1);
    for _ in 0..count {
        let mut changed = false;
        for &(source, target) in links.iter().filter(|(s, t)| s != t) {
            let candidate = (ranks[source] + 1).min(limit);
            if candidate > ranks[target] {
                ranks[target] = candidate;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    ranks
}

/// Top-left [x, y] of every entity. Explicit positions are kept; the rest are
/// laid out in layers (rows for TB, columns for LR) using each entity's real size.
fn entity_positions(
    params: &CreateErd,
    sizes: &[[f64; 2]],
    index: &HashMap<&str, usize>,
) -> Vec<[f64; 2]> {
    let layout = params.layout.clone().unwrap_or_default();
    let [origin_x, origin_y] = layout.origin.unwrap_or([100.0, 100.0]);
    let sibling_gap = layout.sibling_gap.unwrap_or(80.0);
    let layer_gap = layout.layer_gap.unwrap_or(140.0);
    let max_per_line = layout.max_per_line.unwrap_or(6);
    let (sibling_origin, layer_origin) = match params.direction {
        Direction::Tb => (origin_x, origin_y),
        Direction::Lr => (origin_y, origin_x),
    };

    let links: Vec<(usize, usize)> = params
        .relationships
        .iter()
        .map(|r| (index[r.source.as_str()], index[r.target.as_str()]))
        .collect();
    let ranks = entity_ranks(params.entities.len(), &links);
    let mut layers: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, entity) in params.entities.iter().enumerate() {
        if entity.position.is_none() {
            layers.entry(ranks[i]).or_default().push(i);
        }
    }
    let mut positions: Vec<[f64; 2]> = params
        .entities
        .iter()
        .map(|e| e.position.unwrap_or([0.0, 0.0]))
        .collect();
    let mut layer_offset = layer_origin;
    for line in layers
        .values()
        .flat_map(|members| members.chunks(max_per_line))
    {
        let mut sibling_offset = sibling_origin;
        let mut depth: f64 = 0.0;
        for &i in line {
            let [width, height] = sizes[i];
            let (along, across) = match params.direction {
                Direction::Tb => (width, height),
                Direction::Lr => (height, width),
            };
            positions[i] = match params.direction {
                Direction::Tb => [sibling_offset, layer_offset],
                Direction::Lr => [layer_offset, sibling_offset],
            };
            sibling_offset += along + sibling_gap;
            depth = depth.max(across);
        }
        layer_offset += depth + layer_gap;
    }
    positions
}

/// Relationship label: optional verb, then "<source> — <target>" cardinality.
fn relationship_label(rel: &Relationship) -> String {
    let cardinality = format!(
        "{} — {}",
        rel.source_cardinality.label(),
        rel.target_cardinality.label()
    );
    if rel.label.is_empty() {
        cardinality
    } else {
        format!("{}\n{}", rel.label, cardinality)
    }
}

fn validate_entity(entity: &Entity) -> Result<()> {
    let id = &entity.id;
    ensure!(
        crate::storage::identifier(id) && id.len() <= 120,
        "Invalid entity ID (letters, digits, '_' or '-', max 120): {id}"
    );
    ensure!(
        entity.columns.len() <= 100 && entity.indexes.len() <= 50,
        "At most 100 columns and 50 indexes per entity: {id}"
    );
    let mut names = HashSet::new();
    for col in &entity.columns {
        ensure!(
            !col.name.is_empty() && col.name.len() <= 200,
            "Column name must be 1..200 bytes in entity {id}"
        );
        ensure!(
            names.insert(col.name.as_str()),
            "Duplicate column {} in entity {id}",
            col.name
        );
        ensure!(
            !col.data_type.is_empty() && col.data_type.len() <= 100,
            "Column dataType must be 1..100 bytes in entity {id}"
        );
        ensure!(
            col.default_value.as_ref().is_none_or(|v| v.len() <= 100),
            "Column defaultValue must be at most 100 bytes in entity {id}"
        );
    }
    for index in &entity.indexes {
        ensure!(
            !index.name.is_empty() && index.name.len() <= 200,
            "Index name must be 1..200 bytes in entity {id}"
        );
        ensure!(
            !index.columns.is_empty() && index.columns.len() <= 32,
            "Index {} must list 1..32 columns in entity {id}",
            index.name
        );
        for column in &index.columns {
            ensure!(
                names.contains(column.as_str()),
                "Index {} references unknown column {column} in entity {id}",
                index.name
            );
        }
    }
    if let Some(style) = &entity.style {
        style.validate()?;
    }
    Ok(())
}

fn validate(params: &CreateErd) -> Result<HashMap<&str, usize>> {
    ensure!(
        (1..=100).contains(&params.entities.len()),
        "An ERD requires 1..100 entities"
    );
    ensure!(
        params.relationships.len() <= 500,
        "At most 500 relationships per ERD"
    );
    if let Some(style) = &params.style {
        style.validate()?;
    }
    if let Some(layout) = &params.layout {
        layout.validate()?;
    }
    let mut index = HashMap::new();
    for (i, entity) in params.entities.iter().enumerate() {
        validate_entity(entity)?;
        ensure!(
            index.insert(entity.id.as_str(), i).is_none(),
            "Duplicate entity ID: {}",
            entity.id
        );
    }
    let mut seen_rel_ids = HashSet::new();
    for rel in &params.relationships {
        ensure!(
            crate::storage::identifier(&rel.id),
            "Invalid relationship ID: {}",
            rel.id
        );
        ensure!(
            seen_rel_ids.insert(rel.id.as_str()),
            "Duplicate relationship ID: {}",
            rel.id
        );
        for endpoint in [&rel.source, &rel.target] {
            ensure!(
                index.contains_key(endpoint.as_str()),
                "Relationship {} references unknown entity '{endpoint}'",
                rel.id
            );
        }
    }
    Ok(index)
}

/// Body height: text bodies grow per line; table bodies always fit every row.
fn body_height(entity: &Entity, style: &ResolvedEntityStyle) -> f64 {
    match style.body_layout {
        BodyLayout::Text => style.body_height_for(body_lines(entity).len()),
        BodyLayout::Table => {
            let rows = table_body::row_count(entity);
            style
                .body_height_for(rows)
                .max(rows as f64 * style.row_height)
        }
    }
}

/// Header and body shapes of one entity at `origin`, plus the cells of a table body.
fn entity_nodes(
    entity: &Entity,
    style: &ResolvedEntityStyle,
    origin: [f64; 2],
) -> Result<Vec<Node>> {
    let body_origin = [origin[0], origin[1] + style.header_height];
    let text = match style.body_layout {
        BodyLayout::Text => body_lines(entity).join("\n"),
        BodyLayout::Table => String::new(),
    };
    let header = Node {
        id: format!("{}-header", entity.id),
        text: entity.name.clone(),
        shape: style.shape,
        position: Some(origin),
        size: Some([style.width, style.header_height]),
        style: style.shape_style,
        fill_color: Some(style.header_fill.clone()),
        stroke_color: Some(style.header_border.clone()),
        text_color: Some(style.header_text.clone()),
        font_size: Some(style.header_font_size),
        font_weight: style.header_font_weight,
        text_align: style.header_text_align,
        text_vertical_align: style.header_vertical_align,
        text_padding: Some(style.header_padding),
        stroke_width: Some(style.border_width),
    };
    let body = Node {
        id: format!("{}-body", entity.id),
        size: Some([style.width, body_height(entity, style)]),
        text,
        shape: style.shape,
        position: Some(body_origin),
        style: style.shape_style,
        fill_color: Some(style.body_fill.clone()),
        stroke_color: Some(style.body_border.clone()),
        text_color: Some(style.body_text.clone()),
        font_size: Some(style.body_font_size),
        font_weight: style.body_font_weight,
        text_align: style.body_text_align,
        text_vertical_align: style.body_vertical_align,
        text_padding: Some(style.body_padding),
        stroke_width: Some(style.border_width),
    };
    let mut nodes = vec![header, body];
    if style.body_layout == BodyLayout::Table {
        nodes.extend(table_body::cells(entity, style, body_origin)?);
    }
    Ok(nodes)
}

/// Connector between two entity bodies (bodies are taller than headers).
fn relationship_edge(rel: &Relationship, diagram: Option<&RelationshipStyle>) -> Edge {
    let style = resolve_relationship(rel.style.as_ref(), diagram);
    Edge {
        id: rel.id.clone(),
        source: format!("{}-body", rel.source),
        target: format!("{}-body", rel.target),
        text: relationship_label(rel),
        routing: style.routing.unwrap_or(Routing::Orthogonal),
        source_anchor: rel.source_anchor,
        target_anchor: rel.target_anchor,
        start_endpoint: style
            .source_endpoint
            .unwrap_or_else(|| rel.source_cardinality.endpoint()),
        end_endpoint: Some(
            style
                .target_endpoint
                .unwrap_or_else(|| rel.target_cardinality.endpoint()),
        ),
        stroke_color: style.stroke_color,
        stroke_width: style.stroke_width,
        stroke_dash: rel.dashed,
        label_color: style.label_color,
        label_font_size: style.label_font_size,
    }
}

/// Convert a `CreateErd` into the `CreateDiagram` that the storage layer accepts.
/// Every entity gets an explicit position so its header and body stay stacked;
/// the generic diagram layout would place the two shapes independently.
pub fn into_diagram(params: CreateErd) -> Result<CreateDiagram> {
    let index = validate(&params)?;
    let styles: Vec<ResolvedEntityStyle> = params
        .entities
        .iter()
        .map(|e| ResolvedEntityStyle::resolve(e.style.as_ref(), params.style.as_ref()))
        .collect();
    let sizes: Vec<[f64; 2]> = params
        .entities
        .iter()
        .zip(&styles)
        .map(|(entity, style)| {
            [
                style.width,
                style.header_height + body_height(entity, style),
            ]
        })
        .collect();
    let positions = entity_positions(&params, &sizes, &index);

    let mut nodes = Vec::new();
    for ((entity, style), origin) in params.entities.iter().zip(&styles).zip(positions) {
        nodes.extend(entity_nodes(entity, style, origin)?);
    }
    ensure!(
        nodes.len() <= MAX_ERD_SHAPES,
        "ERD needs {} shapes; at most {MAX_ERD_SHAPES} are supported (use fewer entities/columns or the text body layout)",
        nodes.len()
    );
    let edges = params
        .relationships
        .iter()
        .map(|rel| relationship_edge(rel, params.relationship_style.as_ref()))
        .collect();

    Ok(CreateDiagram {
        workspace_id: params.workspace_id,
        title: params.title,
        document_id: params.document_id,
        nodes,
        edges,
        direction: params.direction,
        max_nodes: MAX_ERD_SHAPES,
    })
}

#[cfg(test)]
mod tests;
