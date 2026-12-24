//! Provides helper functions for creating default nodes and other utilities for testing graph
//! implementations.

use shortest_path_finder::nodes::DefaultNode;

/// Creates a new [`DefaultNode`] with the given `id`.
///
/// # Arguments
/// * `id` - A string slice that holds the identifier for the node.
///
/// # Returns
/// * A [`DefaultNode`] instance with the specified `id`.
pub fn node(id: &str) -> DefaultNode {
    DefaultNode::new(id.to_string())
}
