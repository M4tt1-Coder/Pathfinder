//! Integration tests for the directed graph implementation.

#[path = "common/default_node.rs"]
mod default_node;

use shortest_path_finder::{
    DirectedGraph,
    graph::{Graph, directed::DirectedGraphInsertionError},
};

use crate::default_node::node;

// TODO: Add more tests for directed graph, including edge cases and error handling.
//
// - create a directed graph with 'DirectedGraph::new' with a vector of nodes and check that the
// graph contains all the nodes and no edges (unit test)
//
// - a directed graph is never formatted in a string; using the 'Design' traits 'fmt()' function ->
// assert the string representation of the graph is as expected (unit test)
//
// - assert the string representations of the 'DirectedGraphInsertionError' variants are as expected
// (unit test)

#[test]
fn trying_to_insert_an_edge_with_a_missing_weight_returns_an_error() {
    let mut graph = DirectedGraph::default();

    let from = node("A");
    let to = node("B");
    graph.insert_node(from.clone());
    graph.insert_node(to.clone());

    let err = graph
        .insert_edge(&from, &to, None)
        .expect("insertion should fail when weight is missing");

    assert!(matches!(
        err,
    DirectedGraphInsertionError::MissingEdgeWeight { expected_weight }
            if expected_weight == "u16"
    ));
}

#[test]
fn inserting_an_edge_with_a_missing_destination_node_returns_an_error() {
    let mut graph = DirectedGraph::default();

    let from = node("A");
    let to = node("B");
    graph.insert_node(from.clone());

    let err = graph
        .insert_edge(&from, &to, Some(5))
        .expect("insertion should fail when destination node does not exist");

    assert!(matches!(
        err,
        DirectedGraphInsertionError::DestinationNodeDoesNotExist { node_id }
            if node_id == "B"
    ));
}

#[test]
fn try_to_retrieve_neighbors_of_a_node_that_is_not_in_the_graph() {
    let graph = DirectedGraph::default();
    let node = node("A");

    let neighbors: Vec<(String, u16)> = graph
        .neighbors(&node)
        .map(|(n, w)| (n.id.clone(), w))
        .collect();

    assert!(neighbors.is_empty());
}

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
