//! Integration tests for the undirected graph implementation.

#[path = "common/default_node.rs"]
mod default_node;

use shortest_path_finder::{UndirectedGraph, graph::Graph};

use crate::default_node::node;

// TODO: Add more tests for undirected graph, including edge cases and error handling.

#[test]
fn undirected_graph_treats_reversed_duplicate_edges_as_same_edge() {
    let mut graph = UndirectedGraph::default();

    for id in ["A", "B"] {
        graph.insert_node(node(id));
    }

    let node_a = node("A");
    let node_b = node("B");
    assert!(graph.insert_edge(&node_a, &node_b, Some(3)).is_none());

    let duplicate = graph.insert_edge(&node_b, &node_a, Some(3));

    assert!(duplicate.is_some());
    assert_eq!(graph.neighbors(&node_a).count(), 1);
}

#[test]
fn undirected_graph_neighbors_include_both_directions() {
    let mut graph = UndirectedGraph::default();

    for id in ["A", "B", "C"] {
        graph.insert_node(node(id));
    }

    let node_a = node("A");
    let node_b = node("B");
    let node_c = node("C");
    assert!(graph.insert_edge(&node_a, &node_b, Some(4)).is_none());
    assert!(graph.insert_edge(&node_c, &node_a, Some(6)).is_none());

    let mut neighbors: Vec<(String, u16)> = graph
        .neighbors(&node_a)
        .map(|(n, w)| (n.id.clone(), w))
        .collect();
    neighbors.sort_by(|left, right| left.0.cmp(&right.0));

    assert_eq!(neighbors, vec![("B".to_string(), 4), ("C".to_string(), 6)]);
}
