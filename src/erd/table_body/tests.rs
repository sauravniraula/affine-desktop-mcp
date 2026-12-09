use crate::canvas::{Color, Node};
use crate::erd::{CreateErd, into_diagram};
use serde_json::{Value, json};

fn table_json() -> Value {
    json!({
        "workspaceId": "w", "title": "Table ERD",
        "style": {"bodyLayout": "table", "width": 300, "rowHeight": 30},
        "entities": [
            {"id": "users", "name": "users", "columns": [
                {"name": "id", "dataType": "UUID", "primaryKey": true},
                {"name": "email", "dataType": "VARCHAR(255)", "unique": true}
            ]},
            {"id": "orders", "name": "orders", "columns": [
                {"name": "id", "dataType": "BIGINT", "primaryKey": true, "autoIncrement": true},
                {"name": "user_id", "dataType": "UUID", "foreignKey": true, "indexed": true},
                {"name": "note", "dataType": "TEXT", "nullable": true, "defaultValue": "''"}
            ], "indexes": [
                {"name": "idx_orders_user_note", "columns": ["user_id", "note"], "unique": true}
            ]}
        ],
        "relationships": [{"id": "users-orders", "source": "users", "target": "orders"}]
    })
}

fn diagram(value: Value) -> crate::canvas::CreateDiagram {
    into_diagram(serde_json::from_value::<CreateErd>(value).unwrap()).unwrap()
}

fn node<'a>(nodes: &'a [Node], id: &str) -> &'a Node {
    nodes.iter().find(|n| n.id == id).unwrap()
}

fn solid(color: &Option<Color>) -> &str {
    match color {
        Some(Color::Solid(hex)) => hex,
        other => panic!("expected a solid color, got {other:?}"),
    }
}

#[test]
fn table_layout_emits_one_cell_per_key_name_and_type() {
    let result = diagram(table_json());
    // users: header + body + 2×3 cells; orders: header + body + 3×3 cells + 2 index cells.
    assert_eq!(result.nodes.len(), 8 + 13);
    assert_eq!(result.edges[0].source, "users-body");
    assert!(node(&result.nodes, "users-body").text.is_empty());
    assert_eq!(node(&result.nodes, "users-c0k").text, "PK");
    assert_eq!(node(&result.nodes, "users-c0n").text, "id");
    assert_eq!(node(&result.nodes, "users-c1k").text, "UQ");
    assert_eq!(node(&result.nodes, "orders-c0t").text, "BIGINT AI");
    assert_eq!(node(&result.nodes, "orders-c1k").text, "FK IX");
    assert_eq!(node(&result.nodes, "orders-c2t").text, "TEXT? = ''");
    assert_eq!(node(&result.nodes, "orders-i0k").text, "UQ");
    assert_eq!(
        node(&result.nodes, "orders-i0n").text,
        "idx_orders_user_note (user_id, note)"
    );
}

#[test]
fn cells_form_a_grid_inside_the_body() {
    let result = diagram(table_json());
    let body = node(&result.nodes, "orders-body");
    let [left, top] = body.position.unwrap();
    assert_eq!(body.size, Some([300.0, 4.0 * 30.0]));
    // Default widths: key 56, name and type split the remaining 244.
    for (id, x, width) in [
        ("orders-c1k", 0.0, 56.0),
        ("orders-c1n", 56.0, 122.0),
        ("orders-c1t", 178.0, 122.0),
    ] {
        let cell = node(&result.nodes, id);
        assert_eq!(cell.position, Some([left + x, top + 30.0]), "{id}");
        assert_eq!(cell.size, Some([width, 30.0]), "{id}");
    }
    let index_name = node(&result.nodes, "orders-i0n");
    assert_eq!(index_name.position, Some([left + 56.0, top + 90.0]));
    assert_eq!(index_name.size, Some([244.0, 30.0]));
}

#[test]
fn key_cells_use_primary_and_foreign_key_fills() {
    let mut value = table_json();
    value["style"]["primaryKeyFillColor"] = json!("#111111");
    value["style"]["foreignKeyFillColor"] = json!("#222222");
    value["style"]["bodyFillColor"] = json!("#ffffff");
    value["style"]["gridColor"] = json!("#333333");
    let result = diagram(value);
    assert_eq!(
        solid(&node(&result.nodes, "orders-c0k").fill_color),
        "#111111"
    );
    assert_eq!(
        solid(&node(&result.nodes, "orders-c1k").fill_color),
        "#222222"
    );
    assert_eq!(
        solid(&node(&result.nodes, "orders-c2k").fill_color),
        "#ffffff"
    );
    assert_eq!(
        solid(&node(&result.nodes, "orders-c2n").stroke_color),
        "#333333"
    );
}

#[test]
fn custom_column_widths_are_respected_and_overflow_is_rejected() {
    let mut value = table_json();
    value["style"]["keyColumnWidth"] = json!(40);
    value["style"]["nameColumnWidth"] = json!(100);
    let result = diagram(value.clone());
    assert_eq!(node(&result.nodes, "users-c0t").size, Some([160.0, 30.0]));

    value["style"]["nameColumnWidth"] = json!(250);
    let error = into_diagram(serde_json::from_value(value).unwrap())
        .unwrap_err()
        .to_string();
    assert!(error.contains("Table layout needs width"), "{error}");
}

#[test]
fn per_entity_override_keeps_text_body_for_that_entity() {
    let mut value = table_json();
    value["entities"][0]["style"] = json!({"bodyLayout": "text"});
    let result = diagram(value);
    assert!(
        node(&result.nodes, "users-body")
            .text
            .contains("PK id  UUID")
    );
    assert!(!result.nodes.iter().any(|n| n.id.starts_with("users-c")));
}

#[test]
fn large_table_erd_exceeds_the_generic_shape_limit() {
    let columns: Vec<Value> = (0..30)
        .map(|i| json!({"name": format!("col{i}"), "dataType": "INT"}))
        .collect();
    let entities: Vec<Value> = (0..5)
        .map(|i| json!({"id": format!("t{i}"), "name": format!("t{i}"), "columns": columns}))
        .collect();
    let mut value = table_json();
    value["entities"] = json!(entities);
    value["relationships"] = json!([]);
    let result = diagram(value);
    assert_eq!(result.nodes.len(), 5 * (2 + 30 * 3));
    assert!(crate::canvas::layout(&result.nodes, &result.edges, result.direction).is_err());
    assert!(
        crate::canvas::layout_with_limit(
            &result.nodes,
            &result.edges,
            result.direction,
            result.max_nodes
        )
        .is_ok()
    );
}
