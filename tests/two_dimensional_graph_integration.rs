//! Integration tests for the two-dimensional coordinate graph implementation.

use shortest_path_finder::{
    TwoDimensionalCoordinateGraph,
    graph::{Graph, GraphNode},
    nodes::TwoDimensionalNode,
};

// TODO: Add more tests for two-dimensional coordinate graph, including edge cases and error
// handling.

#[test]
fn two_dimensional_graph_supports_f32_coordinates_and_computes_edge_weight() {
    let a = TwoDimensionalNode::<f32>::new(0.0, 0.0, "A".to_string())
        .expect("node A construction should succeed");
    let b = TwoDimensionalNode::<f32>::new(3.0, 4.0, "B".to_string())
        .expect("node B construction should succeed");

    let mut graph =
        TwoDimensionalCoordinateGraph::<f32>::new(vec![a.clone(), b.clone()]);
    assert!(graph.insert_edge(&a, &b, None).is_none());

    let start = graph
        .get_node_by_id("A")
        .expect("graph should contain node A");
    let neighbors: Vec<(String, f32)> = graph
        .neighbors(start)
        .map(|(node, weight)| (node.get_id().to_string(), weight))
        .collect();

    assert_eq!(neighbors.len(), 1);
    assert_eq!(neighbors[0].0, "B");
    assert!((neighbors[0].1 - 5.0).abs() < 1e-6);
}

#[test]
fn two_dimensional_graph_rejects_duplicate_coordinates_even_with_different_ids()
{
    let mut graph = TwoDimensionalCoordinateGraph::<f32>::default();

    let first = TwoDimensionalNode::<f32>::new(7.0, 11.0, "N1".to_string())
        .expect("first node construction should succeed");
    let second = TwoDimensionalNode::<f32>::new(7.0, 11.0, "N2".to_string())
        .expect("second node construction should succeed");

    graph.insert_node(first);
    graph.insert_node(second);

    assert_eq!(graph.get_all_nodes().len(), 1);
}
