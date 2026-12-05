//! Integration tests for file-based graph input parsing.
//!
//! The parser is the main runtime input boundary, so these tests validate
//! successful loading for all supported graph headers and representative
//! malformed input cases.

use std::io::Write;

use shortest_path_finder::{
    data_input::file::{FileInputGraphResult, retrieve_graph_data_from_file},
    graph::Graph,
};

use tempfile::NamedTempFile;

// TODO: (TEST) Review the file input feature and ensure a appropriate test coverage of current
// functions
//
// - FileInputError variant <...>::Io is is never formatted with the Display trait fmt() method
// - the Error trait's source() method is never used in the code base -> all FileInputError variants
// are never executed
// - an invalid file path is never passed to retrieve_graph_data_from_file() -> FileInputError::Io
// - Regex compilation errors (will) never occur in the current code base -> regular expressions are
// correct -> error will never occur
// - edge syntax for an undirected graph edge is never needed -> try to parse the undirected graph
// with wrong edge syntax (could be unit test but as part of a integration it makes more sense)
//      - same for two-dimensional graph edge syntax
// - try to parse a directed / undirected graph with a invalid edge line similar to: 'A->B:8->lol'
// AND 'A->B:8:3' -> ParseError::InvalidEdgeSyntax
// - try parsing a directed / undirected graph with a invalid weight similar to: 'A->B:8.3' ->
// ParseError::InvalidWeight
// - parse two-dimensional graph with two separators in the edge line similar to:
// 'A:0,0=>B:3,4=>C:6,8' -> ParseError::InvalidEdgeSyntax
// - in the 'generate_directed_graph_from_file' function because 'GRAPH_HEADER_REGEX' is always set the
// backup 'compile_line_syntax_regex' is never used (needs to be unit test) ->
// ParseError::RegexCompilationFailed is being returned when the regex compilation fails (will never
// happen in the current code base)
//      - same applies to 'generate_two_dimensional_graph_from_file'
// - test a file with directed graph information with one invalid entry line ->
// ParseError::InvalidDataInput
// - directed / undirected / two dimensional graph file with two similar edge entries should fail ->
// ParseError::GraphInsertionFailed(GraphInsertionError)
// - undirected / two dimensional graph file contains a few blank lines which should be skipped -> normal parsing
// should succeed
// - undirected / two dimensional graph is never called with an edge line with invalid syntax ->
// ParseError::InvalidDataInput
// - directed / undirected / two dimensional graph has valid syntax but for example the weight is to
// big for the (u16 / f32/ ...) type -> 'convert_line_to_graph_date' fails and produces ParseError::InvalidDataInput

/// Counts edges in a directed graph by summing all outgoing neighbor lists.
fn count_directed_edges<G: Graph>(graph: &G) -> usize {
    graph
        .get_all_nodes()
        .iter()
        .map(|node| graph.neighbors(node).count())
        .sum()
}

/// Counts unique undirected edges by halving the bidirectional adjacency total.
fn count_undirected_edges<G: Graph>(graph: &G) -> usize {
    count_directed_edges(graph) / 2
}

fn write_temp_graph(contents: &str) -> NamedTempFile {
    let mut file =
        NamedTempFile::new().expect("temp file creation should succeed");
    file.write_all(contents.as_bytes())
        .expect("temp file write should succeed");
    file.flush().expect("temp file flush should succeed");
    file
}

#[test]
fn parser_reads_directed_graph_from_file() {
    let file = write_temp_graph("D\nA->B:4\nB->C:2\nA->C:10\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("directed parsing should succeed");

    assert!(matches!(result, FileInputGraphResult::DirectedGraph { .. }));

    match result {
        FileInputGraphResult::DirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 3);
            assert_eq!(count_directed_edges(&graph), 3);
        },
        _ => panic!("expected a directed graph result"),
    }
}

#[test]
fn parser_reads_undirected_graph_from_file() {
    let file = write_temp_graph("UN\nA-B:7\nB-C:3\nA-C:9\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("undirected parsing should succeed");

    assert!(matches!(
        result,
        FileInputGraphResult::UndirectedGraph { .. }
    ));

    match result {
        FileInputGraphResult::UndirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 3);
            assert_eq!(count_undirected_edges(&graph), 3);
        },
        _ => panic!("expected an undirected graph result"),
    }
}

#[test]
fn parser_reads_two_dimensional_graph_from_file() {
    let file = write_temp_graph("TD\nA:0,0=>B:3,4\nB:3,4=>C:6,8\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("two-dimensional parsing should succeed");

    assert!(matches!(
        result,
        FileInputGraphResult::TwoDimensionalGraph { .. }
    ));

    match result {
        FileInputGraphResult::TwoDimensionalGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 3);
            assert!(!graph.is_directed());
            assert!(graph.is_weighted());
        },
        _ => panic!("expected a two-dimensional graph result"),
    };
}

#[test]
fn parser_rejects_unknown_graph_header() {
    let file = write_temp_graph("XYZ\nA->B:4\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("header should be invalid"),
        Err(err) => err,
    };

    assert!(err.to_string().contains("Invalid graph header"));
}

#[test]
fn parser_rejects_empty_file() {
    let file = write_temp_graph("");
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("empty file should fail"),
        Err(err) => err,
    };

    assert!(err.to_string().contains("file is empty"));
}

#[test]
fn parser_rejects_invalid_line_syntax() {
    let file = write_temp_graph("D\nA->B:not_a_number\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("invalid line should fail"),
        Err(err) => err,
    };

    let message = err.to_string();
    assert!(message.contains("line 2"));
    assert!(message.contains("Expected directed syntax"));
}

#[test]
fn parser_ignores_whitespace_only_lines() {
    let file = write_temp_graph("D\nA->B:4\n   \n\t\nB->C:2\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("whitespace-only lines should be skipped during parsing");

    match result {
        FileInputGraphResult::DirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 3);
            assert_eq!(count_directed_edges(&graph), 2);
        },
        _ => panic!("expected a directed graph result"),
    };
}

#[test]
fn parser_rejects_prefixed_graph_header() {
    let file = write_temp_graph("D_extra\nA->B:4\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("prefixed header should be invalid"),
        Err(err) => err,
    };

    assert!(
        err.to_string()
            .contains("Expected exactly one of: 'D', 'UN', 'TD'.")
    );
}
