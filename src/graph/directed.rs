//! Directed graph implementation.
//!
//! # Overview
//!
//! This module provides a concrete weighted directed graph type:
//! - [`DirectedGraph`] stores [`DefaultNode`] values and adjacency data.
//! - [`DirectedGraphInsertionError`] reports insertion failures.
//!
//! It implements the shared [`crate::graph::Graph`] trait and
//! is used by shortest-path algorithms such as Dijkstra.
//!
//! # File Abbreviation
//!
//! The graph abbreviation used in file input is `D`.
//!
//! # Usage
//!
//! ```rust
//! use shortest_path_finder::DirectedGraph;
//! use shortest_path_finder::graph::Graph;
//! use shortest_path_finder::nodes::DefaultNode;
//!
//! let mut graph = DirectedGraph::default();
//! let a = DefaultNode::new("A".to_string());
//! let b = DefaultNode::new("B".to_string());
//! graph.insert_node(a.clone());
//! graph.insert_node(b.clone());
//! assert!(graph.insert_edge(&a, &b, Some(5)).is_none());
//! assert!(graph.is_directed());
//! ```

use std::{collections::HashMap, error::Error, fmt::Display};

use crate::{
    graph::{Graph, GraphNode},
    nodes::DefaultNode,
};

// TODO: (IDEA) Making the graph generic over the node type and / or weight type

/// Directed weighted graph using [`DefaultNode`] nodes and adjacency lists.
///
/// # File-format marker
///
/// This graph is represented by the abbreviation `D` in file-input headers.
///
/// # Invariants
///
/// - Duplicate nodes are ignored on insertion.
/// - Duplicate nodes provided at construction time are ignored.
/// - Duplicate edges (same `from` and `to`) are rejected.
/// - Edges can only be inserted if both endpoint nodes exist in the graph.
/// - Neighbor traversal is backed by an index-based adjacency list.
///
/// # Example
/// ```
/// use shortest_path_finder::DirectedGraph;
/// use shortest_path_finder::graph::Graph;
/// use shortest_path_finder::nodes::DefaultNode;
///
/// let mut graph = DirectedGraph::new(vec![
///     DefaultNode::new("A".to_string()),
///     DefaultNode::new("B".to_string()),
/// ]);
/// let from = DefaultNode::new("A".to_string());
/// let to = DefaultNode::new("B".to_string());
/// graph.insert_edge(&from, &to, Some(4));
/// assert_eq!(graph.get_all_nodes().len(), 2);
/// assert_eq!(graph.neighbors(&from).count(), 1);
/// ```
#[derive(Debug, Clone)]
pub struct DirectedGraph {
    /// All nodes currently contained in the graph.
    nodes: Vec<DefaultNode>,
    /// Fast ID-to-index lookup for node access.
    node_index_by_id: HashMap<String, usize>,
    /// Adjacency list storing `(to_index, weight)` for each source node index.
    adjacency: Vec<Vec<(usize, u16)>>,
}

impl Graph for DirectedGraph {
    type Node = DefaultNode;

    type Weight = u16;

    type InsertionError = DirectedGraphInsertionError;

    fn is_directed(&self) -> bool {
        true
    }

    fn neighbors<'a>(
        &'a self,
        u: &Self::Node,
    ) -> Box<dyn Iterator<Item = (&'a Self::Node, Self::Weight)> + 'a> {
        let Some(source_index) = self.node_index_for_id(u.get_id()) else {
            return Box::new(std::iter::empty());
        };

        Box::new(self.adjacency[source_index].iter().map(
            move |(neighbor_index, weight)| {
                (&self.nodes[*neighbor_index], *weight)
            },
        ))
    }

    fn insert_node(&mut self, new_node: Self::Node) {
        if self.does_node_already_exist(&new_node) {
            return;
        }

        let new_index = self.nodes.len();
        self.node_index_by_id
            .insert(new_node.get_id().to_string(), new_index);
        self.nodes.push(new_node);
        self.adjacency.push(Vec::new());
    }

    fn insert_edge(
        &mut self,
        from: &Self::Node,
        to: &Self::Node,
        weight: Option<Self::Weight>,
    ) -> Option<Self::InsertionError> {
        // TODO: (Refactor) If the source or destination node or both does / don't not exist -> don't have to check for edge
        // existence
        if self.does_edge_already_exist(from, to) {
            return Some(DirectedGraphInsertionError::EdgeAlreadyExists {
                from: from.get_id().to_string(),
                to: to.get_id().to_string(),
            });
        }

        let from_index = match self.node_index_for_id(from.get_id()) {
            Some(index) => index,
            None => {
                return Some(
                    DirectedGraphInsertionError::SourceNodeDoesNotExist {
                        node_id: from.get_id().to_string(),
                    },
                );
            },
        };

        let to_index = match self.node_index_for_id(to.get_id()) {
            Some(index) => index,
            None => {
                return Some(
                    DirectedGraphInsertionError::DestinationNodeDoesNotExist {
                        node_id: to.get_id().to_string(),
                    },
                );
            },
        };

        let weight = match weight {
            Some(w) => w,
            None => {
                return Some(DirectedGraphInsertionError::MissingEdgeWeight {
                    expected_weight: "u16".to_string(),
                });
            },
        };

        self.adjacency[from_index].push((to_index, weight));

        None
    }

    fn does_edge_already_exist(
        &self,
        from: &Self::Node,
        to: &Self::Node,
    ) -> bool {
        if let (Some(from_index), Some(to_index)) = (
            self.node_index_for_id(from.get_id()),
            self.node_index_for_id(to.get_id()),
        ) {
            return self.adjacency[from_index]
                .iter()
                .any(|(neighbor_index, _)| *neighbor_index == to_index);
        }
        false
    }

    fn does_node_already_exist(&self, node: &Self::Node) -> bool {
        self.node_index_by_id.contains_key(node.get_id())
    }

    fn get_node_by_id(&self, id: &str) -> Option<&Self::Node> {
        self.node_index_by_id
            .get(id)
            .and_then(|&index| self.nodes.get(index))
    }

    fn get_all_nodes(&self) -> &Vec<Self::Node> {
        &self.nodes
    }

    fn is_weighted(&self) -> bool {
        true
    }

    fn abbreviation() -> String {
        String::from("D")
    }
}

impl DirectedGraph {
    /// Looks up the index of a node by its string identifier.
    ///
    /// # Parameters
    ///
    /// - `id`: Node identifier to resolve.
    ///
    /// # Returns
    ///
    /// - `Some(index)` when the node exists.
    /// - `None` when the node ID is unknown.
    fn node_index_for_id(&self, id: &str) -> Option<usize> {
        self.node_index_by_id.get(id).copied()
    }

    /// Creates a new directed graph from a node vector.
    ///
    /// # Parameters
    ///
    /// - `nodes`: initial node list.
    ///   Duplicate node IDs are ignored.
    ///
    /// # Returns
    ///
    /// A new [`DirectedGraph`] instance.
    ///
    /// # Example
    ///
    /// ```rust
    /// use shortest_path_finder::DirectedGraph;
    /// use shortest_path_finder::graph::Graph;
    ///
    /// let graph = DirectedGraph::new(vec![]);
    /// assert_eq!(graph.get_all_nodes().len(), 0);
    /// ```
    pub fn new(nodes: Vec<DefaultNode>) -> Self {
        let mut graph = Self {
            nodes: Vec::new(),
            node_index_by_id: HashMap::new(),
            adjacency: Vec::new(),
        };

        for node in nodes {
            graph.insert_node(node);
        }

        graph
    }
}

// TODO: (REFACTOR) Improve the Display implementation to show the adjacency list in a more readable
// format

impl Display for DirectedGraph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Nodes: {:?}, Adjacency: {:?}",
            self.nodes, self.adjacency
        )
    }
}

impl Default for DirectedGraph {
    /// Creates an empty directed graph.
    ///
    /// # Example
    ///
    /// ```rust
    /// use shortest_path_finder::DirectedGraph;
    /// use shortest_path_finder::graph::Graph;
    ///
    /// let graph = DirectedGraph::default();
    /// assert!(graph.get_all_nodes().is_empty());
    /// ```
    fn default() -> Self {
        Self::new(vec![])
    }
}

// ----- Implementation of the 'DirectedGraphInsertionError' enum -----

// TODO: (REFACTOR) Remove the `expected_weight` field from the DirectedGraphInsertionError::MissingEdgeWeight variant because currently the graph use the statically weight type 'u16'

/// Errors encountered when mutating a [`DirectedGraph`].
///
/// # When this type is returned
///
/// The directed graph rejects an insertion when one of the following is true:
///
/// - the edge already exists,
/// - the source node is missing,
/// - the destination node is missing,
/// - the caller omits a required edge weight.
///
/// # Variant guide
///
/// - [`DirectedGraphInsertionError::EdgeAlreadyExists`][]: the exact `from -> to`
///   edge is already present.
/// - [`DirectedGraphInsertionError::SourceNodeDoesNotExist`][]: the source node
///   must be inserted before retrying the edge insertion.
/// - [`DirectedGraphInsertionError::DestinationNodeDoesNotExist`][]: the
///   destination node must be inserted before retrying the edge insertion.
/// - [`DirectedGraphInsertionError::MissingEdgeWeight`][]: the graph expects a
///   weight and the caller passed `None`.
///
/// # Example
///
/// ```rust
/// use shortest_path_finder::graph::directed::DirectedGraphInsertionError;
///
/// let err = DirectedGraphInsertionError::SourceNodeDoesNotExist {
///     node_id: "A".to_string(),
/// };
///
/// assert!(err.to_string().contains("Source node 'A' does not exist"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectedGraphInsertionError {
    /// The directed edge from `from` to `to` already exists.
    ///
    /// The graph remains unchanged when this error is returned.
    EdgeAlreadyExists {
        /// ID of the source node whose outgoing edge already exists.
        from: String,
        /// ID of the destination node already targeted by `from`.
        to: String,
    },

    /// The source node does not exist in the graph yet.
    ///
    /// Insert the source node before retrying the edge insertion.
    SourceNodeDoesNotExist {
        /// ID of the missing source node.
        node_id: String,
    },

    /// The destination node does not exist in the graph yet.
    ///
    /// Insert the destination node before retrying the edge insertion.
    DestinationNodeDoesNotExist {
        /// ID of the missing destination node.
        node_id: String,
    },

    /// The caller omitted a required edge weight.
    ///
    /// The `expected_weight` text is intended for diagnostics and usually names
    /// the concrete weight type expected by the graph.
    MissingEdgeWeight {
        /// Human-readable description of the expected weight type.
        expected_weight: String,
    },
}

impl Display for DirectedGraphInsertionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DirectedGraphInsertionError::EdgeAlreadyExists { from, to } => {
                write!(f, "Edge from '{}' to '{}' already exists!", from, to)
            },
            DirectedGraphInsertionError::SourceNodeDoesNotExist { node_id } => {
                write!(
                    f,
                    "Source node '{}' does not exist in the graph!",
                    node_id
                )
            },
            DirectedGraphInsertionError::DestinationNodeDoesNotExist {
                node_id,
            } => {
                write!(
                    f,
                    "Destination node '{}' does not exist in the graph!",
                    node_id
                )
            },
            DirectedGraphInsertionError::MissingEdgeWeight {
                expected_weight,
            } => {
                write!(f, "Missing edge weight: {}", expected_weight)
            },
        }
    }
}

impl Error for DirectedGraphInsertionError {}

// ----- Unit tests for the directed graph -----

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directed_graph_insertion_error_variants_are_correctly_formatted_as_strings()
     {
        let edge_exists_err = DirectedGraphInsertionError::EdgeAlreadyExists {
            from: "A".to_string(),
            to: "B".to_string(),
        };
        assert_eq!(
            edge_exists_err.to_string(),
            "Edge from 'A' to 'B' already exists!"
        );

        let source_missing_err =
            DirectedGraphInsertionError::SourceNodeDoesNotExist {
                node_id: "A".to_string(),
            };
        assert_eq!(
            source_missing_err.to_string(),
            "Source node 'A' does not exist in the graph!"
        );

        let dest_missing_err =
            DirectedGraphInsertionError::DestinationNodeDoesNotExist {
                node_id: "B".to_string(),
            };
        assert_eq!(
            dest_missing_err.to_string(),
            "Destination node 'B' does not exist in the graph!"
        );

        let missing_weight_err =
            DirectedGraphInsertionError::MissingEdgeWeight {
                expected_weight: "u16".to_string(),
            };
        assert_eq!(missing_weight_err.to_string(), "Missing edge weight: u16");
    }

    #[test]
    fn directed_graph_is_correctly_formatted_as_string() {
        let mut graph = DirectedGraph::default();
        let a = DefaultNode::new("A".to_string());
        let b = DefaultNode::new("B".to_string());
        graph.insert_node(a.clone());
        graph.insert_node(b.clone());
        assert!(graph.insert_edge(&a, &b, Some(5)).is_none());

        assert_eq!(
            format!("{}", graph),
            "Nodes: [DefaultNode { id: \"A\" }, DefaultNode { id: \"B\" }], Adjacency: [[(1, 5)], []]"
        );
    }

    #[test]
    fn empty_directed_graph_is_correctly_formatted_as_string() {
        let graph = DirectedGraph::default();

        assert_eq!(format!("{}", graph), "Nodes: [], Adjacency: []");
    }

    #[test]
    fn initializing_directed_graph_using_new_function_with_vector_of_nodes() {
        let a = DefaultNode::new("A".to_string());
        let b = DefaultNode::new("B".to_string());
        let mut graph = DirectedGraph::new(vec![a.clone(), b.clone()]);

        let node_ids: Vec<&str> = graph
            .get_all_nodes()
            .iter()
            .map(GraphNode::get_id)
            .collect();
        assert_eq!(node_ids, vec!["A", "B"]);
        assert!(graph.does_node_already_exist(&a));
        assert!(graph.does_node_already_exist(&b));
        assert!(graph.insert_edge(&a, &b, Some(4)).is_none());

        let neighbors: Vec<(&str, u16)> = graph
            .neighbors(&a)
            .map(|(node, weight)| (node.get_id(), weight))
            .collect();
        assert_eq!(neighbors, vec![("B", 4)]);
    }

    #[test]
    fn creating_a_directed_graph_using_the_new_function_with_duplicate_nodes() {
        let a = DefaultNode::new("A".to_string());
        let b = DefaultNode::new("B".to_string());
        let mut graph = DirectedGraph::new(vec![
            a.clone(),
            b.clone(),
            a.clone(), // Duplicate node
        ]);

        let node_ids: Vec<&str> = graph
            .get_all_nodes()
            .iter()
            .map(GraphNode::get_id)
            .collect();
        assert_eq!(node_ids, vec!["A", "B"]);
        assert!(graph.does_node_already_exist(&a));
        assert!(graph.does_node_already_exist(&b));

        // Verify node_index_by_id stayed aligned with nodes/adjacency after deduplication.
        assert!(graph.insert_edge(&a, &b, Some(6)).is_none());
        let neighbors_a: Vec<(&str, u16)> = graph
            .neighbors(&a)
            .map(|(node, weight)| (node.get_id(), weight))
            .collect();
        assert_eq!(neighbors_a, vec![("B", 6)]);
        assert_eq!(graph.neighbors(&b).count(), 0);
    }
}
