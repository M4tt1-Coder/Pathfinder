//! Integration tests for the directed graph implementation.

#[path = "common/default_node.rs"]
mod default_node;

use shortest_path_finder::{
    DirectedGraph,
    graph::{Graph, directed::DirectedGraphInsertionError},
};

use crate::default_node::node;

// TODO: Add more tests for directed graph, including edge cases and error handling.

#[test]
fn directed_graph_rejects_edge_when_nodes_are_missing() {
    let mut graph = DirectedGraph::default();

    let from = node("A");
    let to = node("B");
    let err = graph
        .insert_edge(&from, &to, Some(5))
        .expect("insertion should fail when nodes do not exist");

    assert!(matches!(
        err,
        DirectedGraphInsertionError::SourceNodeDoesNotExist { node_id }
            if node_id == "A"
    ));
}

#[test]
fn directed_graph_skips_duplicate_nodes_and_prevents_duplicate_edges() {
    let mut graph = DirectedGraph::default();

    graph.insert_node(node("A"));
    graph.insert_node(node("A"));
    graph.insert_node(node("B"));

    assert_eq!(graph.get_all_nodes().len(), 2);

    let from = node("A");
    let to = node("B");
    assert!(graph.insert_edge(&from, &to, Some(1)).is_none());

    let duplicate = graph.insert_edge(&from, &to, Some(1));
    assert!(duplicate.is_some());
    assert_eq!(graph.neighbors(&from).count(), 1);
}

#[test]
fn directed_graph_neighbors_return_outgoing_edges_only() {
    let mut graph = DirectedGraph::default();

    for id in ["A", "B", "C"] {
        graph.insert_node(node(id));
    }

    let node_a = node("A");
    let node_b = node("B");
    let node_c = node("C");
    assert!(graph.insert_edge(&node_a, &node_b, Some(2)).is_none());
    assert!(graph.insert_edge(&node_c, &node_a, Some(8)).is_none());

    let neighbors: Vec<(String, u16)> = graph
        .neighbors(&node_a)
        .map(|(n, w)| (n.id.clone(), w))
        .collect();

    assert_eq!(neighbors, vec![("B".to_string(), 2)]);
}
