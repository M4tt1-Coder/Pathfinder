//! Integration tests for file-based graph input parsing.
//!
//! The parser is the main runtime input boundary, so these tests validate
//! successful loading for all supported graph headers and representative
//! malformed input cases.

use std::io::{ErrorKind, Write};

use shortest_path_finder::{
    TwoDimensionalCoordinateGraph,
    data_input::file::{
        FileInputError, FileInputGraphResult, retrieve_graph_data_from_file,
    },
    error::{DataInputError, ParseError},
    graph::{
        Graph, GraphInsertionError, GraphNode,
        directed::DirectedGraphInsertionError,
        two_dimensional::TwoDimensionalGraphInsertionError,
        undirected::UndirectedGraphInsertionError,
    },
    nodes::trait_decl::CoordinatesNode,
};

use tempfile::NamedTempFile;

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
    write_temp_bytes(contents.as_bytes())
}

fn write_temp_bytes(bytes: &[u8]) -> NamedTempFile {
    let mut file =
        NamedTempFile::new().expect("temp file creation should succeed");
    file.write_all(bytes)
        .expect("temp file write should succeed");
    file.flush().expect("temp file flush should succeed");
    file
}

fn assert_u16_edge_weight<G: Graph<Weight = u16>>(
    graph: &G,
    from_id: &str,
    to_id: &str,
    expected_weight: u16,
) {
    let from = graph
        .get_node_by_id(from_id)
        .unwrap_or_else(|| panic!("expected node '{from_id}' to exist"));
    let weight = graph
        .neighbors(from)
        .find_map(|(neighbor, weight)| {
            (neighbor.get_id() == to_id).then_some(weight)
        })
        .unwrap_or_else(|| {
            panic!("expected edge '{from_id}' -> '{to_id}' to exist")
        });
    assert_eq!(weight, expected_weight);
}

fn assert_td_node_coords(
    graph: &TwoDimensionalCoordinateGraph,
    node_id: &str,
    expected_x: i32,
    expected_y: i32,
) {
    let node = graph
        .get_node_by_id(node_id)
        .unwrap_or_else(|| panic!("expected node '{node_id}' to exist"));
    assert_eq!(node.get_x(), expected_x);
    assert_eq!(node.get_y(), expected_y);
}

fn assert_td_edge_weight(
    graph: &TwoDimensionalCoordinateGraph,
    from_id: &str,
    to_id: &str,
    expected_weight: f32,
) {
    let from = graph
        .get_node_by_id(from_id)
        .unwrap_or_else(|| panic!("expected node '{from_id}' to exist"));
    let weight = graph
        .neighbors(from)
        .find_map(|(neighbor, weight)| {
            (neighbor.get_id() == to_id).then_some(weight)
        })
        .unwrap_or_else(|| {
            panic!("expected edge '{from_id}' <-> '{to_id}' to exist")
        });
    assert!(
        (weight - expected_weight).abs() < 1e-5,
        "expected weight {expected_weight} for edge '{from_id}' <-> '{to_id}', got {weight}"
    );
}

fn assert_invalid_data_input_error(
    contents: &str,
    expected_substrings: &[&str],
) {
    let file = write_temp_graph(contents);
    let path = file.path().to_string_lossy().into_owned();

    let err = retrieve_graph_data_from_file(&path)
        .expect_err("invalid graph input should fail");

    let display = err.to_string();
    assert!(
        display.contains(&path),
        "expected error display '{display}' to contain path '{path}'"
    );

    match err {
        DataInputError::File(FileInputError::Parse {
            file_path,
            source: ParseError::InvalidDataInput(message),
        }) => {
            assert_eq!(file_path, path);
            for expected in expected_substrings {
                assert!(
                    message.contains(expected),
                    "expected message '{message}' to contain '{expected}'"
                );
            }
        },
        other => {
            panic!(
                "expected FileInputError::Parse(InvalidDataInput), got {other:?}"
            )
        },
    }
}

fn assert_invalid_weight_fails(graph_header: &str, edge_line: &str) {
    let contents = format!("{graph_header}\n{edge_line}");
    assert_invalid_data_input_error(
        &contents,
        &[
            "Failed to parse line 2",
            edge_line,
            "Invalid weight value: Weight value is out of range.",
        ],
    );
}

// ----- helper section end -----

#[test]
fn two_dimensional_graph_file_with_duplicate_edges_should_fail() {
    let file = write_temp_graph("TD\nA:0,0=>B:3,4\nA:0,0=>B:3,4\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = retrieve_graph_data_from_file(&path)
        .expect_err("duplicate edges should fail");

    assert!(matches!(
        err,
        DataInputError::File(FileInputError::Parse {
            ref file_path,
            source: ParseError::GraphInsertionFailed(
                GraphInsertionError::TwoDimensional(
                    TwoDimensionalGraphInsertionError::EdgeAlreadyExists { .. }
                )
            ),
        }) if file_path == &path
    ));
}

#[test]
fn two_dimensional_graph_file_with_reversed_duplicate_edge_should_fail() {
    let file = write_temp_graph("TD\nA:0,0=>B:3,4\nB:3,4=>A:0,0\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = retrieve_graph_data_from_file(&path)
        .expect_err("reversed duplicate TD edges should fail");

    assert!(matches!(
        err,
        DataInputError::File(FileInputError::Parse {
            ref file_path,
            source: ParseError::GraphInsertionFailed(
                GraphInsertionError::TwoDimensional(
                    TwoDimensionalGraphInsertionError::EdgeAlreadyExists { .. }
                )
            ),
        }) if file_path == &path
    ));
}

#[test]
fn directed_graph_file_with_duplicate_edges_should_fail() {
    let file = write_temp_graph("D\nA->B:4\nA->B:4\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = retrieve_graph_data_from_file(&path)
        .expect_err("duplicate edges should fail");

    assert!(matches!(
        err,
        DataInputError::File(FileInputError::Parse {
            ref file_path,
            source: ParseError::GraphInsertionFailed(
                GraphInsertionError::Directed(
                    DirectedGraphInsertionError::EdgeAlreadyExists { .. }
                )
            ),
        }) if file_path == &path
    ));
}

#[test]
fn directed_graph_file_allows_opposite_direction_edges() {
    let file = write_temp_graph("D\nA->B:4\nB->A:2\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("opposite-direction edges should succeed in directed graphs");

    match result {
        FileInputGraphResult::DirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 2);
            assert_eq!(count_directed_edges(&graph), 2);
            assert_u16_edge_weight(&graph, "A", "B", 4);
            assert_u16_edge_weight(&graph, "B", "A", 2);
        },
        _ => panic!("expected a directed graph result"),
    }
}

#[test]
fn undirected_graph_file_with_duplicate_edges_should_fail() {
    let file = write_temp_graph("UN\nA-B:7\nB-A:7\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = retrieve_graph_data_from_file(&path)
        .expect_err("duplicate edges should fail");

    assert!(matches!(
        err,
        DataInputError::File(FileInputError::Parse {
            ref file_path,
            source: ParseError::GraphInsertionFailed(
                GraphInsertionError::Undirected(
                    UndirectedGraphInsertionError::EdgeAlreadyExists { .. }
                )
            ),
        }) if file_path == &path
    ));
}

#[test]
fn parsing_of_two_dimensional_graph_file_with_out_of_range_coordinate_fails() {
    assert_invalid_data_input_error(
        "TD\nA:0,0=>B:3,4\nD:6,8=>C:9999999999999999999999999999,2\n",
        &[
            "Failed to parse line 3",
            "D:6,8=>C:9999999999999999999999999999,2",
            "Coordinates must be valid numeric values",
        ],
    );
}

#[test]
fn parsing_of_two_dimensional_graph_file_with_i32_boundary_overflow_fails() {
    let cases = [
        ("TD\nA:2147483648,0=>B:3,4\n", "A:2147483648,0=>B:3,4"),
        ("TD\nA:0,0=>B:3,-2147483649\n", "A:0,0=>B:3,-2147483649"),
    ];

    for (contents, raw_line) in cases {
        assert_invalid_data_input_error(
            contents,
            &[
                "Failed to parse line 2",
                raw_line,
                "Coordinates must be valid numeric values",
            ],
        );
    }
}

#[test]
fn parsing_of_undirected_graph_file_with_invalid_weight_fails() {
    assert_invalid_weight_fails("UN", "A-B:9999999999999999999999999999");
}

#[test]
fn parsing_of_undirected_graph_file_with_u16_max_plus_one_weight_fails() {
    assert_invalid_weight_fails("UN", "A-B:65536");
}

#[test]
fn parsing_of_directed_graph_file_with_invalid_weight_fails() {
    assert_invalid_weight_fails("D", "B->C:9999999999999999999999999999");
}

#[test]
fn parsing_of_directed_graph_file_with_u16_max_plus_one_weight_fails() {
    assert_invalid_weight_fails("D", "B->C:65536");
}

#[test]
fn edge_with_invalid_syntax_in_two_dimensional_graph_file_causes_parse_error() {
    assert_invalid_data_input_error(
        "TD\nA:0,0=>B:3,4=>C:6,8\n",
        &[
            "Invalid syntax at line 2",
            "A:0,0=>B:3,4=>C:6,8",
            "Expected two-dimensional syntax",
        ],
    );
}

#[test]
fn edge_with_invalid_syntax_in_undirected_graph_file_causes_parse_error() {
    assert_invalid_data_input_error(
        "UN\nA-B:7\nB-C:3\nA-C:9->invalid\n",
        &[
            "Invalid syntax at line 4",
            "A-C:9->invalid",
            "Expected undirected syntax",
        ],
    );
}

#[test]
fn parser_rejects_cross_format_edge_syntax() {
    let cases = [
        ("D\nA-B:5\n", "A-B:5", "Expected directed syntax"),
        ("UN\nA->B:5\n", "A->B:5", "Expected undirected syntax"),
        ("TD\nA->B:5\n", "A->B:5", "Expected two-dimensional syntax"),
        ("TD\nA-B:5\n", "A-B:5", "Expected two-dimensional syntax"),
    ];

    for (contents, raw_line, expected_hint) in cases {
        assert_invalid_data_input_error(
            contents,
            &["Invalid syntax at line 2", raw_line, expected_hint],
        );
    }
}

#[test]
fn parser_rejects_negative_weights_and_non_alphanumeric_node_ids() {
    let cases = [
        ("D\nA->B:-5\n", "A->B:-5", "Expected directed syntax"),
        ("UN\nA-B:-5\n", "A-B:-5", "Expected undirected syntax"),
        (
            "D\nnode_1->B:5\n",
            "node_1->B:5",
            "Expected directed syntax",
        ),
        (
            "UN\nStation-42-B:5\n",
            "Station-42-B:5",
            "Expected undirected syntax",
        ),
    ];

    for (contents, raw_line, expected_hint) in cases {
        assert_invalid_data_input_error(
            contents,
            &["Invalid syntax at line 2", raw_line, expected_hint],
        );
    }
}

#[test]
fn parser_reports_original_line_number_after_whitespace_only_lines() {
    assert_invalid_data_input_error(
        "D\nA->B:4\n   \nA->C:bad\n",
        &[
            "Invalid syntax at line 4",
            "A->C:bad",
            "Expected directed syntax",
        ],
    );
}

#[test]
fn missing_graph_file_returns_io_error() {
    let missing_path = "invalid_path.txt";

    let err = retrieve_graph_data_from_file(missing_path)
        .expect_err("invalid path should fail");

    let expected_message =
        format!("Failed to read graph file '{missing_path}'");
    assert!(err.to_string().contains(&expected_message));

    match err {
        DataInputError::File(FileInputError::Io { path, source }) => {
            assert_eq!(path, missing_path);
            assert_eq!(source.kind(), ErrorKind::NotFound);
        },
        other => panic!("expected FileInputError::Io, got {other:?}"),
    }
}

#[test]
fn parser_returns_io_error_for_non_utf8_file() {
    let file = write_temp_bytes(&[0xff, 0xfe, 0xfd]);
    let expected_path = file.path().to_string_lossy().into_owned();

    let err = retrieve_graph_data_from_file(&expected_path)
        .expect_err("non-UTF-8 file should fail");

    match err {
        DataInputError::File(FileInputError::Io { path, source }) => {
            assert_eq!(path, expected_path);
            assert_eq!(source.kind(), ErrorKind::InvalidData);
        },
        other => panic!("expected FileInputError::Io, got {other:?}"),
    }
}

#[test]
fn parser_reads_directed_graph_from_file() {
    let file = write_temp_graph("D\nA->B:4\nB->C:2\nA->C:10\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("directed parsing should succeed");

    match result {
        FileInputGraphResult::DirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 3);
            assert_eq!(count_directed_edges(&graph), 3);
            assert_u16_edge_weight(&graph, "A", "B", 4);
            assert_u16_edge_weight(&graph, "B", "C", 2);
            assert_u16_edge_weight(&graph, "A", "C", 10);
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

    match result {
        FileInputGraphResult::UndirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 3);
            assert_eq!(count_undirected_edges(&graph), 3);
            assert_u16_edge_weight(&graph, "A", "B", 7);
            assert_u16_edge_weight(&graph, "B", "A", 7);
            assert_u16_edge_weight(&graph, "B", "C", 3);
            assert_u16_edge_weight(&graph, "C", "B", 3);
            assert_u16_edge_weight(&graph, "A", "C", 9);
            assert_u16_edge_weight(&graph, "C", "A", 9);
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

    match result {
        FileInputGraphResult::TwoDimensionalGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 3);
            assert_eq!(count_undirected_edges(&graph), 2);
            assert!(!graph.is_directed());
            assert!(graph.is_weighted());
            assert_td_node_coords(&graph, "A", 0, 0);
            assert_td_node_coords(&graph, "B", 3, 4);
            assert_td_node_coords(&graph, "C", 6, 8);
            assert_td_edge_weight(&graph, "A", "B", 5.0);
            assert_td_edge_weight(&graph, "B", "A", 5.0);
            assert_td_edge_weight(&graph, "B", "C", 5.0);
            assert_td_edge_weight(&graph, "C", "B", 5.0);
        },
        _ => panic!("expected a two-dimensional graph result"),
    }
}

#[test]
fn parser_reads_two_dimensional_graph_with_negative_coordinates() {
    let file = write_temp_graph("TD\nA:-3,-4=>B:0,0\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("TD graph with negative coordinates should succeed");

    match result {
        FileInputGraphResult::TwoDimensionalGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 2);
            assert_eq!(count_undirected_edges(&graph), 1);
            assert_td_node_coords(&graph, "A", -3, -4);
            assert_td_node_coords(&graph, "B", 0, 0);
            assert_td_edge_weight(&graph, "A", "B", 5.0);
        },
        _ => panic!("expected a two-dimensional graph result"),
    }
}

#[test]
fn parser_reads_multi_character_alphanumeric_node_ids() {
    let file = write_temp_graph("D\nNode1->Hub2:5\n");
    let path = file.path().to_string_lossy().into_owned();

    let result = retrieve_graph_data_from_file(&path)
        .expect("multi-character alphanumeric node IDs should succeed");

    match result {
        FileInputGraphResult::DirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 2);
            assert_eq!(count_directed_edges(&graph), 1);
            assert_u16_edge_weight(&graph, "Node1", "Hub2", 5);
        },
        _ => panic!("expected a directed graph result"),
    }
}

#[test]
fn parser_accepts_u16_boundary_weights_for_directed_and_undirected_graphs() {
    let directed_file = write_temp_graph("D\nA->B:0\nB->C:65535\n");
    let directed_path = directed_file.path().to_string_lossy().into_owned();

    match retrieve_graph_data_from_file(&directed_path)
        .expect("directed u16 boundary weights should succeed")
    {
        FileInputGraphResult::DirectedGraph(graph) => {
            assert_u16_edge_weight(&graph, "A", "B", 0);
            assert_u16_edge_weight(&graph, "B", "C", u16::MAX);
        },
        _ => panic!("expected a directed graph result"),
    }

    let undirected_file = write_temp_graph("UN\nA-B:0\nB-C:65535\n");
    let undirected_path = undirected_file.path().to_string_lossy().into_owned();

    match retrieve_graph_data_from_file(&undirected_path)
        .expect("undirected u16 boundary weights should succeed")
    {
        FileInputGraphResult::UndirectedGraph(graph) => {
            assert_u16_edge_weight(&graph, "A", "B", 0);
            assert_u16_edge_weight(&graph, "B", "C", u16::MAX);
        },
        _ => panic!("expected an undirected graph result"),
    }
}

#[test]
fn parser_accepts_case_insensitive_and_whitespace_padded_headers() {
    let directed_file = write_temp_graph("d\nA->B:4\n");
    let directed_path = directed_file.path().to_string_lossy().into_owned();
    assert!(matches!(
        retrieve_graph_data_from_file(&directed_path)
            .expect("lowercase 'd' header should succeed"),
        FileInputGraphResult::DirectedGraph(_)
    ));

    let undirected_file = write_temp_graph("  un  \nA-B:7\n");
    let undirected_path = undirected_file.path().to_string_lossy().into_owned();
    assert!(matches!(
        retrieve_graph_data_from_file(&undirected_path)
            .expect("padded lowercase 'un' header should succeed"),
        FileInputGraphResult::UndirectedGraph(_)
    ));

    let td_file = write_temp_graph("  Td  \nA:0,0=>B:3,4\n");
    let td_path = td_file.path().to_string_lossy().into_owned();
    assert!(matches!(
        retrieve_graph_data_from_file(&td_path)
            .expect("padded mixed-case 'Td' header should succeed"),
        FileInputGraphResult::TwoDimensionalGraph(_)
    ));
}

#[test]
fn parser_ignores_leading_blank_lines_before_header() {
    let file = write_temp_graph("\n\nD\nA->B:4\n");
    let path = file.path().to_string_lossy().into_owned();

    match retrieve_graph_data_from_file(&path)
        .expect("leading blank lines before header should be ignored")
    {
        FileInputGraphResult::DirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 2);
            assert_eq!(count_directed_edges(&graph), 1);
            assert_u16_edge_weight(&graph, "A", "B", 4);
        },
        _ => panic!("expected a directed graph result"),
    }
}

#[test]
fn parser_reads_header_only_files_as_empty_graphs() {
    let directed_file = write_temp_graph("D\n");
    let directed_path = directed_file.path().to_string_lossy().into_owned();
    match retrieve_graph_data_from_file(&directed_path)
        .expect("header-only directed file should succeed")
    {
        FileInputGraphResult::DirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 0);
            assert_eq!(count_directed_edges(&graph), 0);
        },
        _ => panic!("expected a directed graph result"),
    }

    let undirected_file = write_temp_graph("UN\n   \n");
    let undirected_path = undirected_file.path().to_string_lossy().into_owned();
    match retrieve_graph_data_from_file(&undirected_path)
        .expect("header-only undirected file should succeed")
    {
        FileInputGraphResult::UndirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 0);
            assert_eq!(count_undirected_edges(&graph), 0);
        },
        _ => panic!("expected an undirected graph result"),
    }

    let td_file = write_temp_graph("TD\n\t\n");
    let td_path = td_file.path().to_string_lossy().into_owned();
    match retrieve_graph_data_from_file(&td_path)
        .expect("header-only TD file should succeed")
    {
        FileInputGraphResult::TwoDimensionalGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 0);
            assert_eq!(count_undirected_edges(&graph), 0);
        },
        _ => panic!("expected a two-dimensional graph result"),
    }
}

#[test]
fn parser_handles_crlf_line_endings_and_trimmed_edge_lines() {
    let file = write_temp_graph("D\r\n  A->B:4  \r\n\tB->C:2\t");
    let path = file.path().to_string_lossy().into_owned();

    match retrieve_graph_data_from_file(&path)
        .expect("CRLF line endings and padded edge lines should succeed")
    {
        FileInputGraphResult::DirectedGraph(graph) => {
            assert_eq!(graph.get_all_nodes().len(), 3);
            assert_eq!(count_directed_edges(&graph), 2);
            assert_u16_edge_weight(&graph, "A", "B", 4);
            assert_u16_edge_weight(&graph, "B", "C", 2);
        },
        _ => panic!("expected a directed graph result"),
    }
}

#[test]
fn parser_rejects_unknown_graph_header() {
    let file = write_temp_graph("XYZ\nA->B:4\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = retrieve_graph_data_from_file(&path)
        .expect_err("header should be invalid");

    assert!(err.to_string().contains("Invalid graph header"));
    assert!(matches!(
        err,
        DataInputError::File(FileInputError::Parse {
            ref file_path,
            source: ParseError::InvalidHeader(ref header),
        }) if file_path == &path && header == "XYZ"
    ));
}

#[test]
fn parser_rejects_empty_file() {
    assert_invalid_data_input_error("", &["file is empty"]);
}

#[test]
fn parser_rejects_whitespace_only_file() {
    assert_invalid_data_input_error("   \n\t\n  ", &["file is empty"]);
}

#[test]
fn parser_rejects_invalid_line_syntax_for_directed_graph() {
    assert_invalid_data_input_error(
        "D\nA->B:not_a_number\n",
        &["line 2", "A->B:not_a_number", "Expected directed syntax"],
    );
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
            assert_u16_edge_weight(&graph, "A", "B", 4);
            assert_u16_edge_weight(&graph, "B", "C", 2);
        },
        _ => panic!("expected a directed graph result"),
    }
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
            assert_u16_edge_weight(&graph, "A", "B", 7);
            assert_u16_edge_weight(&graph, "B", "A", 7);
            assert_u16_edge_weight(&graph, "B", "C", 3);
            assert_u16_edge_weight(&graph, "C", "B", 3);
        },
        _ => panic!("expected an undirected graph result"),
    }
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
            assert_eq!(count_undirected_edges(&graph), 2);
            assert!(!graph.is_directed());
            assert!(graph.is_weighted());
            assert_td_node_coords(&graph, "A", 0, 0);
            assert_td_node_coords(&graph, "B", 3, 4);
            assert_td_node_coords(&graph, "C", 6, 8);
            assert_td_edge_weight(&graph, "A", "B", 5.0);
            assert_td_edge_weight(&graph, "B", "A", 5.0);
            assert_td_edge_weight(&graph, "B", "C", 5.0);
            assert_td_edge_weight(&graph, "C", "B", 5.0);
        },
        _ => panic!("expected a two-dimensional graph result"),
    }
}

#[test]
fn parser_rejects_prefixed_graph_header() {
    let file = write_temp_graph("D_extra\nA->B:4\n");
    let path = file.path().to_string_lossy().into_owned();

    let err = retrieve_graph_data_from_file(&path)
        .expect_err("prefixed header should be invalid");

    assert!(
        err.to_string()
            .contains("Expected exactly one of: 'D', 'UN', 'TD'.")
    );
    assert!(matches!(
        err,
        DataInputError::File(FileInputError::Parse {
            ref file_path,
            source: ParseError::InvalidHeader(ref header),
        }) if file_path == &path && header == "D_extra"
    ));
}
