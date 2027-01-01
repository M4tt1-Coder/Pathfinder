//! Integration tests for the directed graph implementation.

#[path = "common/default_node.rs"]
mod default_node;

#[path = "common/directed_graph.rs"]
mod directed_graph;

use shortest_path_finder::{
    DirectedGraph,
    graph::{Graph, directed::DirectedGraphInsertionError},
};

use crate::{
    default_node::node,
    directed_graph::{collect_neighbors, collect_node_ids},
};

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

    assert_eq!(
        err,
        DirectedGraphInsertionError::MissingEdgeWeight {
            expected_weight: "u16".to_string(),
        }
    );
    assert!(!graph.does_edge_already_exist(&from, &to));
    assert!(collect_neighbors(&graph, &from).is_empty());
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

    assert_eq!(
        err,
        DirectedGraphInsertionError::DestinationNodeDoesNotExist {
            node_id: "B".to_string(),
        }
    );
    assert_eq!(graph.get_all_nodes().len(), 1);
    assert!(collect_neighbors(&graph, &from).is_empty());
}

#[test]
fn inserting_an_edge_with_a_missing_source_node_returns_an_error() {
    let mut graph = DirectedGraph::default();

    let from = node("A");
    let to = node("B");
    graph.insert_node(to.clone());

    let err = graph
        .insert_edge(&from, &to, Some(5))
        .expect("insertion should fail when source node does not exist");

    assert_eq!(
        err,
        DirectedGraphInsertionError::SourceNodeDoesNotExist {
            node_id: "A".to_string(),
        }
    );

    assert_eq!(graph.get_all_nodes().len(), 1);
    assert!(graph.does_node_already_exist(&to));
    assert!(!graph.does_node_already_exist(&from));
    assert!(collect_neighbors(&graph, &to).is_empty());
}

#[test]
fn try_to_retrieve_neighbors_of_a_node_that_is_not_in_the_graph() {
    let empty_graph = DirectedGraph::default();
    assert!(collect_neighbors(&empty_graph, &node("A")).is_empty());

    let mut non_empty_graph = DirectedGraph::default();
    let a = node("A");
    let b = node("B");
    non_empty_graph.insert_node(a.clone());
    non_empty_graph.insert_node(b.clone());
    assert!(non_empty_graph.insert_edge(&a, &b, Some(5)).is_none());

    assert!(collect_neighbors(&non_empty_graph, &node("Missing")).is_empty());
}

#[test]
fn directed_graph_rejects_edge_when_both_nodes_are_missing() {
    let mut graph = DirectedGraph::default();

    let from = node("A");
    let to = node("B");
    let err = graph
        .insert_edge(&from, &to, Some(5))
        .expect("insertion should fail when both nodes do not exist");

    assert_eq!(
        err,
        DirectedGraphInsertionError::SourceNodeDoesNotExist {
            node_id: "A".to_string(),
        }
    );
    assert!(graph.get_all_nodes().is_empty());
}

#[test]
fn directed_graph_skips_duplicate_nodes() {
    let mut graph = DirectedGraph::default();

    graph.insert_node(node("A"));
    graph.insert_node(node("A"));
    graph.insert_node(node("B"));

    assert_eq!(collect_node_ids(&graph), vec!["A", "B"]);
}

#[test]
fn directed_graph_rejects_duplicate_edge_and_preserves_original_weight() {
    let mut graph = DirectedGraph::default();

    let from = node("A");
    let to = node("B");
    graph.insert_node(from.clone());
    graph.insert_node(to.clone());
    assert!(graph.insert_edge(&from, &to, Some(1)).is_none());

    let duplicate = graph
        .insert_edge(&from, &to, Some(99))
        .expect("duplicate edge insertion should fail");

    assert_eq!(
        duplicate,
        DirectedGraphInsertionError::EdgeAlreadyExists {
            from: "A".to_string(),
            to: "B".to_string(),
        }
    );
    assert_eq!(collect_neighbors(&graph, &from), vec![("B".to_string(), 1)]);
}

#[test]
fn directed_graph_ignores_duplicate_node_after_edges_exist_and_preserves_indices()
 {
    let mut graph = DirectedGraph::default();

    let a = node("A");
    let b = node("B");
    let c = node("C");
    graph.insert_node(a.clone());
    graph.insert_node(b.clone());
    assert!(graph.insert_edge(&a, &b, Some(5)).is_none());

    graph.insert_node(a.clone());
    graph.insert_node(c.clone());
    assert!(graph.insert_edge(&b, &c, Some(3)).is_none());

    assert_eq!(collect_node_ids(&graph), vec!["A", "B", "C"]);
    assert_eq!(collect_neighbors(&graph, &a), vec![("B".to_string(), 5)]);
    assert_eq!(collect_neighbors(&graph, &b), vec![("C".to_string(), 3)]);
    assert!(collect_neighbors(&graph, &c).is_empty());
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

    assert_eq!(
        collect_neighbors(&graph, &node_a),
        vec![("B".to_string(), 2)]
    );
    assert!(collect_neighbors(&graph, &node_b).is_empty());
    assert_eq!(
        collect_neighbors(&graph, &node_c),
        vec![("A".to_string(), 8)]
    );
}

#[test]
fn directed_graph_allows_opposite_direction_edges_with_independent_weights() {
    let mut graph = DirectedGraph::default();

    let a = node("A");
    let b = node("B");
    graph.insert_node(a.clone());
    graph.insert_node(b.clone());

    assert!(graph.insert_edge(&a, &b, Some(4)).is_none());
    assert!(graph.insert_edge(&b, &a, Some(9)).is_none());

    assert_eq!(collect_neighbors(&graph, &a), vec![("B".to_string(), 4)]);
    assert_eq!(collect_neighbors(&graph, &b), vec![("A".to_string(), 9)]);
}

#[test]
fn directed_graph_supports_self_loops_and_rejects_duplicate_self_loops() {
    let mut graph = DirectedGraph::default();

    let a = node("A");
    graph.insert_node(a.clone());

    assert!(graph.insert_edge(&a, &a, Some(3)).is_none());
    assert!(graph.does_edge_already_exist(&a, &a));
    assert_eq!(collect_neighbors(&graph, &a), vec![("A".to_string(), 3)]);

    let duplicate = graph
        .insert_edge(&a, &a, Some(10))
        .expect("duplicate self-loop insertion should fail");
    assert_eq!(
        duplicate,
        DirectedGraphInsertionError::EdgeAlreadyExists {
            from: "A".to_string(),
            to: "A".to_string(),
        }
    );
    assert_eq!(collect_neighbors(&graph, &a), vec![("A".to_string(), 3)]);
}

#[test]
fn does_edge_already_exist_handles_direction_missing_edges_and_missing_nodes() {
    let mut graph = DirectedGraph::default();

    let a = node("A");
    let b = node("B");
    let c = node("C");
    let missing_one = node("X");
    let missing_two = node("Y");

    graph.insert_node(a.clone());
    graph.insert_node(b.clone());
    graph.insert_node(c.clone());
    assert!(graph.insert_edge(&a, &b, Some(4)).is_none());

    assert!(graph.does_edge_already_exist(&a, &b));
    assert!(!graph.does_edge_already_exist(&b, &a));
    assert!(!graph.does_edge_already_exist(&a, &c));
    assert!(!graph.does_edge_already_exist(&missing_one, &b));
    assert!(!graph.does_edge_already_exist(&a, &missing_two));
    assert!(!graph.does_edge_already_exist(&missing_one, &missing_two));
}

#[test]
fn directed_graph_supports_multiple_outgoing_edges_and_empty_sink_neighbors() {
    let mut graph = DirectedGraph::default();

    let a = node("A");
    let b = node("B");
    let c = node("C");
    let d = node("D");
    for n in [&a, &b, &c, &d] {
        graph.insert_node(n.clone());
    }

    assert!(graph.insert_edge(&a, &b, Some(2)).is_none());
    assert!(graph.insert_edge(&a, &c, Some(7)).is_none());
    assert!(graph.insert_edge(&a, &d, Some(1)).is_none());

    let mut neighbors = collect_neighbors(&graph, &a);
    neighbors.sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        neighbors,
        vec![
            ("B".to_string(), 2),
            ("C".to_string(), 7),
            ("D".to_string(), 1),
        ]
    );
    assert!(collect_neighbors(&graph, &b).is_empty());
    assert!(collect_neighbors(&graph, &c).is_empty());
    assert!(collect_neighbors(&graph, &d).is_empty());
}

#[test]
fn get_node_by_id_and_does_node_already_exist_reflect_graph_membership() {
    let mut graph = DirectedGraph::default();
    let a = node("A");
    let b = node("B");

    assert!(graph.get_node_by_id("A").is_none());
    assert!(!graph.does_node_already_exist(&a));

    graph.insert_node(a.clone());

    assert_eq!(graph.get_node_by_id("A"), Some(&a));
    assert!(graph.does_node_already_exist(&a));
    assert!(graph.get_node_by_id("B").is_none());
    assert!(!graph.does_node_already_exist(&b));
}

#[test]
fn directed_graph_accepts_u16_boundary_weights() {
    let mut graph = DirectedGraph::default();
    let a = node("A");
    let b = node("B");
    let c = node("C");
    graph.insert_node(a.clone());
    graph.insert_node(b.clone());
    graph.insert_node(c.clone());

    assert!(graph.insert_edge(&a, &b, Some(0)).is_none());
    assert!(graph.insert_edge(&b, &c, Some(u16::MAX)).is_none());

    assert_eq!(collect_neighbors(&graph, &a), vec![("B".to_string(), 0)]);
    assert_eq!(
        collect_neighbors(&graph, &b),
        vec![("C".to_string(), u16::MAX)]
    );
}

#[test]
fn directed_graph_insert_edge_follows_current_error_precedence() {
    let mut graph = DirectedGraph::default();
    let a = node("A");
    let b = node("B");
    let missing_source = node("X");
    let missing_dest = node("Y");

    graph.insert_node(a.clone());
    graph.insert_node(b.clone());
    assert!(graph.insert_edge(&a, &b, Some(4)).is_none());

    assert_eq!(
        graph.insert_edge(&a, &b, None),
        Some(DirectedGraphInsertionError::EdgeAlreadyExists {
            from: "A".to_string(),
            to: "B".to_string(),
        })
    );
    assert_eq!(collect_neighbors(&graph, &a), vec![("B".to_string(), 4)]);

    assert_eq!(
        graph.insert_edge(&missing_source, &b, None),
        Some(DirectedGraphInsertionError::SourceNodeDoesNotExist {
            node_id: "X".to_string(),
        })
    );

    assert_eq!(
        graph.insert_edge(&a, &missing_dest, None),
        Some(DirectedGraphInsertionError::DestinationNodeDoesNotExist {
            node_id: "Y".to_string(),
        })
    );

    assert_eq!(
        graph.insert_edge(&missing_source, &missing_dest, None),
        Some(DirectedGraphInsertionError::SourceNodeDoesNotExist {
            node_id: "X".to_string(),
        })
    );
}

#[test]
fn cloning_directed_graph_creates_an_independent_copy() {
    let mut original = DirectedGraph::default();
    let a = node("A");
    let b = node("B");
    let c = node("C");
    original.insert_node(a.clone());
    original.insert_node(b.clone());
    assert!(original.insert_edge(&a, &b, Some(5)).is_none());

    let mut cloned = original.clone();
    cloned.insert_node(c.clone());
    assert!(cloned.insert_edge(&b, &c, Some(8)).is_none());
    assert!(cloned.insert_edge(&a, &c, Some(2)).is_none());

    assert_eq!(collect_node_ids(&original), vec!["A", "B"]);
    assert_eq!(collect_neighbors(&original, &a), vec![("B".to_string(), 5)]);
    assert!(collect_neighbors(&original, &b).is_empty());

    assert_eq!(collect_node_ids(&cloned), vec!["A", "B", "C"]);
    let mut cloned_a_neighbors = collect_neighbors(&cloned, &a);
    cloned_a_neighbors.sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        cloned_a_neighbors,
        vec![("B".to_string(), 5), ("C".to_string(), 2)]
    );
    assert_eq!(collect_neighbors(&cloned, &b), vec![("C".to_string(), 8)]);
}

#[test]
fn directed_graph_reports_expected_metadata_and_empty_default() {
    let graph = DirectedGraph::default();

    assert!(graph.get_all_nodes().is_empty());
    assert!(graph.is_directed());
    assert!(graph.is_weighted());
    assert_eq!(DirectedGraph::abbreviation(), "D");
}

#[test]
fn directed_graph_treats_node_ids_as_case_sensitive_and_allows_empty_id() {
    let mut graph = DirectedGraph::default();
    let upper = node("A");
    let lower = node("a");
    let empty = node("");

    graph.insert_node(upper.clone());
    graph.insert_node(lower.clone());
    graph.insert_node(empty.clone());

    assert_eq!(graph.get_all_nodes().len(), 3);
    assert_eq!(graph.get_node_by_id("A"), Some(&upper));
    assert_eq!(graph.get_node_by_id("a"), Some(&lower));
    assert_eq!(graph.get_node_by_id(""), Some(&empty));

    assert!(graph.insert_edge(&empty, &upper, Some(1)).is_none());
    assert!(graph.insert_edge(&upper, &lower, Some(2)).is_none());

    assert_eq!(
        collect_neighbors(&graph, &empty),
        vec![("A".to_string(), 1)]
    );
    assert_eq!(
        collect_neighbors(&graph, &upper),
        vec![("a".to_string(), 2)]
    );
    assert!(collect_neighbors(&graph, &lower).is_empty());
}
