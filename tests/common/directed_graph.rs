//! Helper functions for the directed graph integration tests.

use shortest_path_finder::{DirectedGraph, graph::Graph, nodes::DefaultNode};

/// Collects the neighbors of a given source node in the directed graph and returns them as a vector
/// of tuples containing the neighbor's ID and the edge weight.
pub fn collect_neighbors(
    graph: &DirectedGraph,
    source: &DefaultNode,
) -> Vec<(String, u16)> {
    graph
        .neighbors(source)
        .map(|(n, w)| (n.id.clone(), w))
        .collect()
}

/// Collects the IDs of all nodes in the directed graph and returns them as a vector of strings.
pub fn collect_node_ids(graph: &DirectedGraph) -> Vec<String> {
    graph.get_all_nodes().iter().map(|n| n.id.clone()).collect()
}
