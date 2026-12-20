//! Integration tests for file-based graph input parsing.
//!
//! The parser is the main runtime input boundary, so these tests validate
//! successful loading for all supported graph headers and representative
//! malformed input cases.

use std::io::Write;

use shortest_path_finder::{
    data_input::file::{
        FileInputError, FileInputGraphResult, retrieve_graph_data_from_file,
    },
    error::{DataInputError, ParseError},
    graph::{
        Graph, GraphInsertionError, directed::DirectedGraphInsertionError,
        two_dimensional::TwoDimensionalGraphInsertionError,
        undirected::UndirectedGraphInsertionError,
    },
};

use tempfile::NamedTempFile;

// TODO: (TEST) Review the file input feature and ensure a appropriate test coverage of current
// functions
//
// - directed / undirected / two dimensional graph has valid syntax but for example the weight is to
// big for the (u16 / f32/ ...) type -> 'convert_line_to_graph_date' fails and produces ParseError::InvalidDataInput

// ----- helper -----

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

fn test_parsing_of_undirected_or_directed_graph_file_with_invalid_weight_fails(
    graph_header: &str,
    edge_line: &str,
) {
    let file = write_temp_graph(&format!("{}\n{}", graph_header, edge_line));
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("invalid weight should fail"),
        Err(err) => err,
    };

    assert!(err.to_string().contains("Failed to parse line 2"));
    assert!(err.to_string().contains(edge_line));
    assert!(
        err.to_string()
            .contains("Invalid weight value: Weight value is out of range.")
    );
}

// ----- helper section end -----

#[test]
fn two_dimensional_graph_file_with_duplicate_edges_should_fail() {
    let file = write_temp_graph("TD\nA:0,0=>B:3,4\nA:0,0=>B:3,4\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("duplicate edges should fail"),
        Err(err) => err,
    };

    assert!(matches!(
        err,
        DataInputError::File(FileInputError::Parse {
            source: ParseError::GraphInsertionFailed(
                GraphInsertionError::TwoDimensional(
                    TwoDimensionalGraphInsertionError::EdgeAlreadyExists { .. }
                )
            ),
            ..
        })
    ));
}

#[test]
fn directed_graph_file_with_duplicate_edges_should_fail() {
    let file = write_temp_graph("D\nA->B:4\nA->B:4\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("duplicate edges should fail"),
        Err(err) => err,
    };

    assert!(matches!(
        err,
        DataInputError::File(FileInputError::Parse {
            source: ParseError::GraphInsertionFailed(
                GraphInsertionError::Directed(
                    DirectedGraphInsertionError::EdgeAlreadyExists { .. }
                )
            ),
            ..
        })
    ));
}

#[test]
fn undirected_graph_file_with_duplicate_edges_should_fail() {
    let file = write_temp_graph("UN\nA-B:7\nB-A:7\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("duplicate edges should fail"),
        Err(err) => err,
    };

    assert!(matches!(
        err,
        DataInputError::File(FileInputError::Parse {
            source: ParseError::GraphInsertionFailed(
                GraphInsertionError::Undirected(
                    UndirectedGraphInsertionError::EdgeAlreadyExists { .. }
                )
            ),
            ..
        })
    ));
}

#[test]
fn parsing_of_two_dimensional_graph_file_with_invalid_weight_fails() {
    let file = write_temp_graph(
        "TD\nA:0,0=>B:3,4\nD:6,8=>C:9999999999999999999999999999,2\n",
    );
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("invalid weight should fail"),
        Err(err) => err,
    };

    assert!(err.to_string().contains("Failed to parse line 3"));
    assert!(
        err.to_string()
            .contains("D:6,8=>C:9999999999999999999999999999,2")
    );
    assert!(err.to_string().contains(path.as_str()));
    assert!(
        err.to_string()
            .contains("Coordinates must be valid numeric values")
    );
}

#[test]
fn parsing_of_undirected_graph_file_with_invalid_weight_fails() {
    test_parsing_of_undirected_or_directed_graph_file_with_invalid_weight_fails(
        "UN",
        "A-B:9999999999999999999999999999",
    );
}

#[test]
fn parsing_of_directed_graph_file_with_invalid_weight_fails() {
    test_parsing_of_undirected_or_directed_graph_file_with_invalid_weight_fails(
        "D",
        "B->C:9999999999999999999999999999",
    );
}

#[test]
fn edge_with_invalid_syntax_in_two_dimensional_graph_file_causes_parse_error() {
    let file = write_temp_graph("TD\nA:0,0=>B:3,4=>C:6,8\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("invalid edge syntax should fail"),
        Err(err) => err,
    };

    assert!(err.to_string().contains("Invalid syntax at line 2"));
    assert!(err.to_string().contains("A:0,0=>B:3,4=>C:6,8"));
    assert!(err.to_string().contains("Expected two-dimensional syntax"));
}

#[test]
fn edge_with_invalid_syntax_in_undirected_graph_file_causes_parse_error() {
    let file = write_temp_graph("UN\nA-B:7\nB-C:3\nA-C:9->invalid\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = match retrieve_graph_data_from_file(&path) {
        Ok(_) => panic!("invalid edge syntax should fail"),
        Err(err) => err,
    };

    assert!(err.to_string().contains("Invalid syntax at line 4"));
    assert!(err.to_string().contains("A-C:9->invalid"));
    assert!(err.to_string().contains("Expected undirected syntax"));
}

#[test]
fn path_file_is_invalid_and_io_error_is_displayed_to_stout() {
    let path = "invalid_path.txt";

    let err = match retrieve_graph_data_from_file(path) {
        Ok(_) => panic!("invalid path should fail"),
        Err(err) => err,
    };

    // The error message should contain the path and indicate a failure to read the file. 'fmt()'
    // method is called on the FileInputError::Io variant, which formats the error message for
    // display.
    let expected_message = format!("Failed to read graph file '{}'", path);
    assert!(err.to_string().contains(&expected_message));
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
fn parser_rejects_invalid_line_syntax_for_directed_graph() {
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
fn parser_ignores_whitespace_only_lines_in_directed_graph_file() {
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
fn parser_ignores_whitespace_only_lines_in_undirected_graph_file() {
    let file = write_temp_graph("UN\nA-B:7\n   \n\t\nB-C:3\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("whitespace-only lines should be skipped during parsing");

    match result {
        FileInputGraphResult::UndirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 3);
            assert_eq!(count_undirected_edges(&graph), 2);
        },
        _ => panic!("expected an undirected graph result"),
    };
}

#[test]
fn parser_ignores_whitespace_only_lines_in_two_dimensional_graph_file() {
    let file = write_temp_graph("TD\nA:0,0=>B:3,4\n   \n\t\nB:3,4=>C:6,8\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("whitespace-only lines should be skipped during parsing");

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
