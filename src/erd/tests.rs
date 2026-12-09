use super::*;
use crate::canvas::{Color, FontWeight, Shape, TextAlign};
use serde_json::{Value, json};

fn erd(value: Value) -> CreateErd {
    serde_json::from_value(value).unwrap()
}

fn simple_json() -> Value {
    json!({
        "workspaceId": "w", "title": "Test ERD",
        "entities": [
            {"id": "users", "name": "users", "columns": [
                {"name": "id", "dataType": "UUID", "primaryKey": true},
                {"name": "email", "dataType": "VARCHAR(255)", "unique": true}
            ]},
            {"id": "orders", "name": "orders", "columns": [
                {"name": "id", "dataType": "BIGINT", "primaryKey": true, "autoIncrement": true},
                {"name": "user_id", "dataType": "UUID", "foreignKey": true, "indexed": true},
                {"name": "created_at", "dataType": "TIMESTAMP", "defaultValue": "now()"},
                {"name": "note", "dataType": "TEXT", "nullable": true}
            ], "indexes": [
                {"name": "idx_orders_user_created", "columns": ["user_id", "created_at"]},
                {"name": "uq_orders_note", "columns": ["note"], "unique": true}
            ]}
        ],
        "relationships": [{"id": "users-orders", "source": "users", "target": "orders",
            "sourceCardinality": "one", "targetCardinality": "zeroOrMore", "label": "places"}]
    })
}

fn simple_erd() -> CreateErd {
    erd(simple_json())
}

fn node<'a>(diagram: &'a CreateDiagram, id: &str) -> &'a Node {
    diagram.nodes.iter().find(|n| n.id == id).unwrap()
}

fn position_of(diagram: &CreateDiagram, id: &str) -> [f64; 2] {
    node(diagram, id).position.unwrap()
}

#[test]
fn into_diagram_produces_header_and_body_per_entity() {
    let diagram = into_diagram(simple_erd()).unwrap();
    assert_eq!(diagram.nodes.len(), 4);
    assert_eq!(diagram.edges.len(), 1);
    assert!(crate::canvas::layout(&diagram.nodes, &diagram.edges, diagram.direction).is_ok());
}

#[test]
fn default_style_is_bold_header_and_normal_body() {
    let diagram = into_diagram(simple_erd()).unwrap();
    assert!(matches!(
        node(&diagram, "users-header").font_weight,
        FontWeight::Bold
    ));
    assert!(matches!(
        node(&diagram, "users-body").font_weight,
        FontWeight::Normal
    ));
    assert_eq!(node(&diagram, "users-header").size, Some([300.0, 50.0]));
}

#[test]
fn column_tags_constraints_and_defaults_render_in_body() {
    let diagram = into_diagram(simple_erd()).unwrap();
    let users = &node(&diagram, "users-body").text;
    assert!(users.contains("PK id  UUID"));
    assert!(users.contains("UQ email  VARCHAR(255)"));
    let orders = &node(&diagram, "orders-body").text;
    assert!(orders.contains("PK id  BIGINT AI"));
    assert!(orders.contains("FK,IX user_id  UUID"));
    assert!(orders.contains("created_at  TIMESTAMP = now()"));
    assert!(orders.contains("note  TEXT?"));
}

#[test]
fn composite_indexes_render_after_separator_and_grow_body() {
    let diagram = into_diagram(simple_erd()).unwrap();
    let body = node(&diagram, "orders-body");
    let lines: Vec<&str> = body.text.lines().collect();
    assert_eq!(lines[4], INDEX_SEPARATOR);
    assert_eq!(lines[5], "IX idx_orders_user_created (user_id, created_at)");
    assert_eq!(lines[6], "UQ uq_orders_note (note)");
    assert_eq!(body.size, Some([300.0, 7.0 * 36.0]));
}

#[test]
fn index_with_unknown_column_is_rejected() {
    let mut value = simple_json();
    value["entities"][1]["indexes"][0]["columns"] = json!(["missing"]);
    let error = into_diagram(erd(value)).unwrap_err().to_string();
    assert!(error.contains("unknown column missing"));
}

#[test]
fn duplicate_column_is_rejected() {
    let mut value = simple_json();
    value["entities"][0]["columns"][1]["name"] = json!("id");
    assert!(into_diagram(erd(value)).is_err());
}

#[test]
fn diagram_style_applies_and_entity_style_overrides_per_field() {
    let mut value = simple_json();
    value["style"] = json!({
        "width": 420, "headerHeight": 60, "rowHeight": 24, "shape": "roundedRect",
        "borderWidth": 4, "headerFillColor": "#ff0000", "bodyTextColor": "#00ff00",
        "headerFontSize": 22, "bodyFontSize": 15, "headerFontWeight": "normal",
        "bodyTextAlign": "center", "bodyPadding": [4, 6]
    });
    value["entities"][0]["style"] = json!({"headerFillColor": "#0000ff", "width": 200});
    let diagram = into_diagram(erd(value)).unwrap();

    let users_header = node(&diagram, "users-header");
    assert!(matches!(&users_header.fill_color, Some(Color::Solid(c)) if c == "#0000ff"));
    assert_eq!(users_header.size, Some([200.0, 60.0]));
    assert!(matches!(users_header.shape, Shape::RoundedRect));
    assert_eq!(users_header.stroke_width, Some(4.0));
    assert_eq!(users_header.font_size, Some(22.0));
    assert!(matches!(users_header.font_weight, FontWeight::Normal));

    let orders_header = node(&diagram, "orders-header");
    assert!(matches!(&orders_header.fill_color, Some(Color::Solid(c)) if c == "#ff0000"));
    // Header border defaults to the header fill when not set.
    assert!(matches!(&orders_header.stroke_color, Some(Color::Solid(c)) if c == "#ff0000"));

    let orders_body = node(&diagram, "orders-body");
    assert_eq!(orders_body.size, Some([420.0, 7.0 * 24.0]));
    assert!(matches!(&orders_body.text_color, Some(Color::Solid(c)) if c == "#00ff00"));
    assert!(matches!(orders_body.text_align, TextAlign::Center));
    assert_eq!(orders_body.text_padding, Some([4.0, 6.0]));
    assert_eq!(
        orders_body.position.unwrap()[1],
        orders_header.position.unwrap()[1] + 60.0
    );
}

#[test]
fn fixed_body_height_overrides_row_based_height() {
    let mut value = simple_json();
    value["entities"][1]["style"] = json!({"bodyHeight": 500});
    let diagram = into_diagram(erd(value)).unwrap();
    assert_eq!(node(&diagram, "orders-body").size, Some([300.0, 500.0]));
}

#[test]
fn out_of_range_sizes_are_rejected() {
    for style in [
        json!({"width": 5}),
        json!({"rowHeight": 0}),
        json!({"headerHeight": -1}),
    ] {
        let mut value = simple_json();
        value["style"] = style;
        assert!(into_diagram(erd(value)).is_err());
    }
}

#[test]
fn relationship_style_applies_with_per_relationship_override() {
    let mut value = simple_json();
    value["relationshipStyle"] = json!({
        "strokeColor": "#123456", "strokeWidth": 3, "routing": "curve",
        "labelColor": "#abcdef", "labelFontSize": 12
    });
    value["relationships"][0]["style"] = json!({"strokeWidth": 5, "targetEndpoint": "diamond"});
    value["relationships"][0]["sourceAnchor"] = json!("right");
    let diagram = into_diagram(erd(value)).unwrap();
    let edge = &diagram.edges[0];
    assert!(matches!(&edge.stroke_color, Some(Color::Solid(c)) if c == "#123456"));
    assert_eq!(edge.stroke_width, Some(5.0));
    assert!(matches!(edge.routing, Routing::Curve));
    assert!(matches!(&edge.label_color, Some(Color::Solid(c)) if c == "#abcdef"));
    assert_eq!(edge.label_font_size, Some(12.0));
    assert!(matches!(edge.end_endpoint, Some(Endpoint::Diamond)));
    assert!(matches!(edge.start_endpoint, Endpoint::None));
    assert!(matches!(edge.source_anchor, Some(Anchor::Right)));
}

#[test]
fn relationship_defaults_connect_bodies_with_cardinality_label() {
    let diagram = into_diagram(simple_erd()).unwrap();
    let edge = &diagram.edges[0];
    assert_eq!(edge.source, "users-body");
    assert_eq!(edge.target, "orders-body");
    assert_eq!(edge.text, "places\n1 — 0..*");
    assert_eq!(edge.stroke_width, Some(1.5));
    assert!(matches!(edge.routing, Routing::Orthogonal));
    assert!(!edge.stroke_dash);
}

#[test]
fn cardinality_endpoint_mapping() {
    assert!(matches!(Cardinality::One.endpoint(), Endpoint::None));
    assert!(matches!(
        Cardinality::ZeroOrOne.endpoint(),
        Endpoint::Circle
    ));
    assert!(matches!(Cardinality::OneOrMore.endpoint(), Endpoint::Arrow));
    assert!(matches!(
        Cardinality::ZeroOrMore.endpoint(),
        Endpoint::Arrow
    ));
}

#[test]
fn invalid_references_and_ids_are_rejected() {
    let mut duplicate = simple_json();
    duplicate["entities"][1]["id"] = json!("users");
    assert!(into_diagram(erd(duplicate)).is_err());

    let mut unknown = simple_json();
    unknown["relationships"][0]["source"] = json!("nonexistent");
    assert!(into_diagram(erd(unknown)).is_err());

    let mut empty = simple_json();
    empty["entities"] = json!([]);
    empty["relationships"] = json!([]);
    assert!(into_diagram(erd(empty)).is_err());
}

#[test]
fn dashed_relationship_sets_stroke_dash() {
    let mut value = simple_json();
    value["relationships"][0]["dashed"] = json!(true);
    assert!(into_diagram(erd(value)).unwrap().edges[0].stroke_dash);
}

#[test]
fn auto_layout_stacks_body_under_header_and_parent_above_child() {
    let diagram = into_diagram(simple_erd()).unwrap();
    let header = position_of(&diagram, "users-header");
    let body = position_of(&diagram, "users-body");
    assert_eq!(header, [100.0, 100.0]);
    assert_eq!(body, [header[0], header[1] + 50.0]);
    assert!(position_of(&diagram, "orders-header")[1] > body[1]);
}

#[test]
fn layout_spacing_is_customizable() {
    let mut value = simple_json();
    value["layout"] = json!({"origin": [0, 0], "layerGap": 10});
    let diagram = into_diagram(erd(value)).unwrap();
    assert_eq!(position_of(&diagram, "users-header"), [0.0, 0.0]);
    // users: header 50 + body max(40, 2 rows × 36) = 122; plus the 10px gap.
    assert_eq!(position_of(&diagram, "orders-header"), [0.0, 132.0]);
}

#[test]
fn max_per_line_wraps_unrelated_entities() {
    let mut value = simple_json();
    value["relationships"] = json!([]);
    value["layout"] = json!({"maxPerLine": 1});
    let diagram = into_diagram(erd(value)).unwrap();
    let users = position_of(&diagram, "users-header");
    let orders = position_of(&diagram, "orders-header");
    assert_eq!(users[0], orders[0]);
    assert!(orders[1] > users[1]);
}

#[test]
fn lr_direction_places_child_to_the_right() {
    let mut value = simple_json();
    value["direction"] = json!("LR");
    let diagram = into_diagram(erd(value)).unwrap();
    let parent_x = position_of(&diagram, "users-header")[0];
    assert!(position_of(&diagram, "orders-header")[0] > parent_x + 300.0);
}

#[test]
fn cyclic_and_self_relationships_are_laid_out() {
    let mut value = simple_json();
    let rels = value["relationships"].as_array_mut().unwrap();
    rels.push(json!({"id": "back", "source": "orders", "target": "users"}));
    rels.push(json!({"id": "self", "source": "users", "target": "users", "dashed": true}));
    let diagram = into_diagram(erd(value)).unwrap();
    assert!(crate::canvas::layout(&diagram.nodes, &diagram.edges, diagram.direction).is_ok());
}

#[test]
fn explicit_position_offsets_body_below_header() {
    let mut value = simple_json();
    value["entities"][0]["position"] = json!([700, 200]);
    let diagram = into_diagram(erd(value)).unwrap();
    assert_eq!(position_of(&diagram, "users-header"), [700.0, 200.0]);
    assert_eq!(position_of(&diagram, "users-body"), [700.0, 250.0]);
}
