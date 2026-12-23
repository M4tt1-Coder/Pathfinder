//! File-based graph parsing for the Pathfinder application.
//!
//! # Overview
//!
//! This module reads text files and converts them into one concrete graph representation:
//! - [`DirectedGraph`] for directed, weighted edges,
//! - [`UndirectedGraph`] for undirected, weighted edges,
//! - [`TwoDimensionalCoordinateGraph`] for two-dimensional coordinate edges.
//!
//! The public entrypoint is [`retrieve_graph_data_from_file`].
//!
//! # Input Format
//!
//! The parser infers graph type from the first line and expects all following non-empty lines to
//! use the same graph encoding. In the current implementation and test files, the first line is a
//! graph-type marker and must match one of the following (trimmed, ASCII case-insensitive, with no
//! extra prefix or suffix):
//! - `D` for directed graph input,
//! - `UN` for undirected graph input,
//! - `TD` for two-dimensional graph input.
//!
//! Important current behavior:
//! - The first line is used only for graph-type detection.
//! - Graph edges are built from lines after the first line.
//! - Therefore, the first line is a header marker and is not parsed as an edge.
//!
//! ## Supported edge patterns
//!
//! ```text
//! Header line:  D | UN | TD
//! Directed:     <from>-><to>:<weight>         (example: A->B:7)
//! Undirected:   <from>-<to>:<weight>          (example: A-B:7)
//! 2D edge line: <from>:x,y=><to>:x,y          (example: A:0,0=>B:4,2)
//! ```
//!
//! # Validation and consistency rules
//!
//! - The file must contain at least one line.
//! - The first line must identify a supported graph type (`D`, `UN`, or `TD`, trimmed and ASCII
//!   case-insensitive, with no extra characters).
//! - Every remaining parsed line must match the syntax expected by the detected graph type.
//! - Whitespace-only lines are ignored.
//! - A file produces exactly one [`FileInputGraphResult`] variant, selected by the header line.
//! - Duplicate edges are rejected and fail parsing with [`ParseError::GraphInsertionFailed`],
//!   wrapping the graph-specific `EdgeAlreadyExists` error.
//! - The first line is consumed for type detection and is not inserted as an edge.
//! - Two-dimensional file input is parsed and inserted into
//!   [`TwoDimensionalCoordinateGraph`] by the internal graph-generation pipeline.
//! - Syntax validation runs before line conversion, so malformed lines (including non-numeric or
//!   negative weights in `D`/`UN` files) are reported as syntax errors via
//!   [`ParseError::InvalidDataInput`]. Digit-only weights that overflow `u16` fail conversion in
//!   [`convert_line_to_graph_data`] with [`ParseError::InvalidWeight`] (inner
//!   [`InvalidWeightError::OutOfRange`]) and are then wrapped in [`ParseError::InvalidDataInput`]
//!   with line context. For `TD` files, negative coordinates are syntactically valid, while
//!   out-of-range `i32` coordinates fail with [`ParseError::InvalidInteger`] and are likewise
//!   wrapped in [`ParseError::InvalidDataInput`].
//! - Two-dimensional parsing currently uses
//!   [`crate::nodes::TwoDimensionalNode<i32>`] and
//!   therefore produces
//!   [`crate::graph::TwoDimensionalCoordinateGraph<i32>`].
//!
//! # Usage Examples
//!
//! Runnable doctest with a temporary graph file:
//!
//! ```rust
//! use shortest_path_finder::data_input::file::{
//!     retrieve_graph_data_from_file, FileInputGraphResult,
//! };
//! use std::{
//!     fs,
//!     time::{SystemTime, UNIX_EPOCH},
//! };
//!
//! let unique_id = SystemTime::now()
//!     .duration_since(UNIX_EPOCH)
//!     .expect("system clock should be after UNIX epoch")
//!     .as_nanos();
//! let file_path =
//!     std::env::temp_dir().join(format!("pathfinder-file-input-doc-{}.txt", unique_id));
//! fs::write(&file_path, "D\nA->B:7\nB->C:2\n").expect("temporary graph file should be writable");
//!
//! let file_path_owned = file_path.to_string_lossy().into_owned();
//! let parsed = retrieve_graph_data_from_file(&file_path_owned).expect("graph file should parse");
//! assert!(matches!(parsed, FileInputGraphResult::DirectedGraph(_)));
//!
//! let _ = fs::remove_file(&file_path);
//! ```
//!
//! Repository fixture example:
//!
//! ```no_run
//! use shortest_path_finder::data_input::file::retrieve_graph_data_from_file;
//!
//! let parsed = retrieve_graph_data_from_file("test_files/directed_graph.txt");
//! assert!(parsed.is_ok());
//! ```
//!
//! The fixture example is marked as `no_run` because it depends on repository-local files.

use std::{
    error::Error,
    fmt, fs, io,
    path::Path,
    str::{FromStr, Lines},
};

use once_cell::sync::OnceCell;
use regex::Regex;
use strum_macros::{EnumIter, EnumString};

use crate::{
    error::{
        DataInputError,
        parse_error::{InvalidWeightError, ParseError},
    },
    graph::{Graph, GraphInsertionError, GraphWeightType},
    nodes::{DefaultNode, NodeType, TwoDimensionalNode},
    {DirectedGraph, TwoDimensionalCoordinateGraph, UndirectedGraph},
};

// TODO: (Feature) Add feature that users can choose different coordinate types for the
// two-dimensional graph input. This would require changes in the parsing logic and the expected
// syntax for two-dimensional edges. For example, we could allow users to specify the coordinate
// type in the header line (e.g., `TD<i32>`) and then parse the coordinates accordingly in
// `convert_line_to_graph_data`. This would make the file input more flexible and compatible with
// different use cases.

// TODO: (FEATURE) Think of moving parsing logic for graphs into single separate modules for each
// graph -> improve testability (test when 'compile_line_syntax_regexes' [should maybe called
// before any graph parser functions can start running] is being used

// ----- Module-level variables and types -----

/// Precompiled regexes for validating graph line syntax.
///
/// This is initialized once per process to avoid repeated compilation and to ensure that any
/// regex setup failure is surfaced as a parser error instead of a panic. The regexes are used for
/// validating the syntax of edge lines according to the detected graph type.
///
/// The regex patterns are:
/// - Directed: `^[A-Za-z0-9]+->[A-Za-z0-9]+:[0-9]+$`
/// - Undirected: `^[A-Za-z0-9]+-[A-Za-z0-9]+:[0-9]+$`
/// - Two-dimensional: `^[A-Za-z0-9]+:-?[0-9]+,-?[0-9]+=>[A-Za-z0-9]+:-?[0-9]+,-?[0-9]+$`
///
/// Note: Node IDs are restricted to `[A-Za-z0-9]+` in file input. IDs with other characters (e.g.
/// `Station-42`, `node_1`) are not supported and will fail validation. Keep node names to letters
/// and digits only when using file-based graph input.
static GRAPH_EDGE_SYNTAX_REGEXES: OnceCell<LineSyntaxRegexes> = OnceCell::new();

// ----- Implementation of the 'FoundGraphType' enum -----

/// Enumerates graph kinds that can be detected while parsing file input.
///
/// # Purpose
///
/// [`FoundGraphType`] acts as a normalized discriminator after format detection. It allows parser
/// functions to branch into graph-type specific parsing without relying on raw string checks.
///
/// # Derive behavior
///
/// The enum derives `EnumString` (case-insensitive aliases on each variant), `PartialEq`, and
/// `EnumIter` (used for iterating over all variants in unit tests). File-header detection in
/// [`determine_graph_from_first_line`] does not call `FromStr`; instead, it matches trimmed input
/// ASCII case-insensitively against each graph type's `abbreviation()` (`D`, `UN`, `TD`).
#[derive(EnumString, PartialEq, EnumIter)]
enum FoundGraphType {
    /// Undirected graph input.
    ///
    /// Represents the `UN` file-header form for undirected input.
    #[strum(serialize = "Undirected", serialize = "UN", ascii_case_insensitive)]
    UN,
    /// Directed graph input.
    ///
    /// Represents the `D` file-header form for directed input.
    #[strum(serialize = "Directed", serialize = "D", ascii_case_insensitive)]
    D,
    /// Two-dimensional coordinate graph input.
    ///
    /// Represents the `TD` file-header form for two-dimensional input.
    #[strum(
        serialize = "TwoDimensional",
        serialize = "TD",
        ascii_case_insensitive
    )]
    TD,
}

// ----- Implementation of the 'LineSyntaxRegexes' struct -----

/// Precompiled regex matchers for supported line syntaxes.
///
/// This struct is initialized once per process to avoid repeated compilation and to ensure that any
/// regex setup failure is surfaced as a parser error instead of a panic.
#[derive(Debug)]
struct LineSyntaxRegexes {
    /// Regex for directed lines (`A->B:7`).
    directed: Regex,
    /// Regex for undirected lines (`A-B:7`).
    undirected: Regex,
    /// Regex for two-dimensional lines (`A:0,0=>B:4,2`).
    two_dimensional: Regex,
}

// ----- Implementation of the 'FileInputGraphResult' enum -----

/// Parsed graph payload returned by the file-input pipeline.
///
/// Each successfully parsed file yields exactly one variant, matching the graph-type header
/// (`D`, `UN`, or `TD`) on line 1.
///
/// # Variants
///
/// - [`FileInputGraphResult::DirectedGraph`]: directed, weighted graph from `A->B:7` lines.
/// - [`FileInputGraphResult::UndirectedGraph`]: undirected, weighted graph from `A-B:7` lines.
/// - [`FileInputGraphResult::TwoDimensionalGraph`]: coordinate graph from `A:0,0=>B:4,2` lines.
///
/// # Example
///
/// ```rust
/// use shortest_path_finder::data_input::file::FileInputGraphResult;
///
/// fn graph_kind(result: &FileInputGraphResult) -> &'static str {
///     match result {
///         FileInputGraphResult::DirectedGraph(_) => "directed",
///         FileInputGraphResult::UndirectedGraph(_) => "undirected",
///         FileInputGraphResult::TwoDimensionalGraph(_) => "two-dimensional",
///     }
/// }
///
/// let directed = FileInputGraphResult::DirectedGraph(Default::default());
/// assert_eq!(graph_kind(&directed), "directed");
/// ```
#[derive(Debug)]
pub enum FileInputGraphResult {
    /// Directed graph parsed from a `D` header file.
    DirectedGraph(DirectedGraph),
    /// Undirected graph parsed from a `UN` header file.
    UndirectedGraph(UndirectedGraph),
    /// Two-dimensional coordinate graph parsed from a `TD` header file.
    TwoDimensionalGraph(TwoDimensionalCoordinateGraph),
}

/// Top-level error type for file-input graph loading.
///
/// This enum preserves source errors from both file I/O and parser execution,
/// making it easier for callers to distinguish filesystem failures from input
/// format/validation issues.
///
/// # Variant semantics
///
/// - [`FileInputError::Io`]: Reading raw file text failed (includes `path`).
/// - [`FileInputError::Parse`]: Reading succeeded, but parser validation failed
///   (includes `file_path` and the underlying [`ParseError`] as `source`).
///
/// # Example
///
/// ```rust
/// use shortest_path_finder::data_input::file::FileInputError;
/// use shortest_path_finder::error::ParseError;
///
/// let parse_error = FileInputError::Parse {
///     file_path: "graph.txt".to_string(),
///     source: ParseError::InvalidDataInput("bad input".to_string()),
/// };
/// assert!(matches!(parse_error, FileInputError::Parse { .. }));
///
/// let io_error = FileInputError::Io {
///     path: "graph.txt".to_string(),
///     source: std::io::Error::other("read failed"),
/// };
/// assert!(matches!(io_error, FileInputError::Io { .. }));
/// ```
#[derive(Debug)]
pub enum FileInputError {
    /// File reading failed.
    Io {
        /// Path that could not be read.
        path: String,
        /// Underlying I/O error returned by the filesystem.
        source: io::Error,
    },
    /// File content was read but could not be parsed into a graph.
    Parse {
        /// Path of the file that was parsed and caused the error.
        file_path: String,
        /// Underlying parsing error returned by the graph parser.
        source: ParseError,
    },
}

impl fmt::Display for FileInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileInputError::Io { path, source } => {
                write!(f, "Failed to read graph file '{}': {}", path, source)
            },
            FileInputError::Parse { file_path, source } => {
                write!(
                    f,
                    "Failed to parse graph from file '{}': {}",
                    file_path, source
                )
            },
        }
    }
}

impl Error for FileInputError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            FileInputError::Io { source, .. } => Some(source),
            FileInputError::Parse { source, .. } => Some(source),
        }
    }
}

// ----- Public endpoint of the file input module -----

/// Reads a graph definition file and parses it into one concrete graph result.
///
/// # Parameters
///
/// - `file_path`: Relative or absolute path to the graph input file.
///
/// # Returns
///
/// - `Ok(FileInputGraphResult)` with the variant that matches the detected file header.
/// - `Err(DataInputError)` wrapping [`FileInputError`] if the file cannot be read or if
///   parsing/validation fails.
///
/// # Errors
///
/// This function can fail when:
/// - the provided file does not exist,
/// - the file content cannot be decoded as UTF-8 text,
/// - the input lines do not follow the expected syntax,
/// - or graph generation fails due to semantic validation errors.
///
/// Error variants (returned inside [`DataInputError::File`]):
/// - [`FileInputError::Io`] wraps filesystem failures with path context.
/// - [`FileInputError::Parse`] wraps parser failures from [`ParseError`].
///
/// # Examples
///
/// Successful parsing with a temporary file:
///
/// ```rust
/// use shortest_path_finder::data_input::file::{
///     retrieve_graph_data_from_file, FileInputGraphResult,
/// };
/// use std::{
///     fs,
///     time::{SystemTime, UNIX_EPOCH},
/// };
///
/// let unique_id = SystemTime::now()
///     .duration_since(UNIX_EPOCH)
///     .expect("system clock should be after UNIX epoch")
///     .as_nanos();
/// let path = std::env::temp_dir().join(format!("pathfinder-doc-directed-{}.txt", unique_id));
/// fs::write(&path, "D\nA->B:4\nB->C:3\n").expect("temporary graph file should be writable");
///
/// let path_owned = path.to_string_lossy().into_owned();
/// let result = retrieve_graph_data_from_file(&path_owned).expect("temporary graph should parse");
/// assert!(matches!(result, FileInputGraphResult::DirectedGraph(_)));
///
/// let _ = fs::remove_file(path);
/// ```
///
/// I/O failure classification:
///
/// ```rust
/// use shortest_path_finder::data_input::file::{
///     retrieve_graph_data_from_file,
///     FileInputError,
/// };
/// use shortest_path_finder::error::DataInputError;
///
/// let err = retrieve_graph_data_from_file(".")
///     .expect_err("a directory path cannot be read as graph file text");
///
/// assert!(matches!(err, DataInputError::File(FileInputError::Io { .. })));
/// ```
///
/// Parse failure classification:
///
/// ```rust
/// use shortest_path_finder::data_input::file::{
///     retrieve_graph_data_from_file,
///     FileInputError,
/// };
/// use std::{
///     fs,
///     time::{SystemTime, UNIX_EPOCH},
/// };
/// use shortest_path_finder::error::DataInputError;
///
/// let unique_id = SystemTime::now()
///     .duration_since(UNIX_EPOCH)
///     .expect("system clock should be after UNIX epoch")
///     .as_nanos();
/// let path = std::env::temp_dir().join(format!("pathfinder-doc-invalid-{}.txt", unique_id));
/// // Header announces directed format but edge uses undirected syntax.
/// fs::write(&path, "D\nA-B:4\n").expect("temporary graph file should be writable");
///
/// let path_owned = path.to_string_lossy().into_owned();
/// let err = retrieve_graph_data_from_file(&path_owned)
///     .expect_err("invalid directed line should return parse error");
/// assert!(matches!(err, DataInputError::File(FileInputError::Parse { .. })));
///
/// let _ = fs::remove_file(path);
/// ```
pub fn retrieve_graph_data_from_file(
    file_path: &str,
) -> Result<FileInputGraphResult, DataInputError> {
    // Normalize user input into a path handle used by std::fs.
    let rel_path = Path::new(file_path);

    // Read full file text eagerly and preserve path context on I/O errors.
    let file_content =
        fs::read_to_string(rel_path).map_err(|source| FileInputError::Io {
            path: file_path.to_string(),
            source,
        })?;

    let res = generate_graph_from_file(file_content).map_err(|err| {
        FileInputError::Parse {
            file_path: file_path.to_string(),
            source: err,
        }
    })?;

    Ok(res)
}

/// Compiles all regexes required for line-syntax validation.
///
/// # Node ID constraint
///
/// All three formats restrict node IDs to the character class `[A-Za-z0-9]+`.
/// IDs containing other characters (e.g. `Station-42`, `node_1`) are **not**
/// supported in file input and will fail validation. Keep node names to letters
/// and digits only when using file-based graph input.
///
/// # Regex patterns
///
/// - Directed: `^[A-Za-z0-9]+->[A-Za-z0-9]+:[0-9]+$`
/// - Undirected: `^[A-Za-z0-9]+-[A-Za-z0-9]+:[0-9]+$`
/// - Two-dimensional: `^[A-Za-z0-9]+:-?[0-9]+,-?[0-9]+=>[A-Za-z0-9]+:-?[0-9]+,-?[0-9]+$`
///
/// # Errors
///
/// Returns [`ParseError::RegexCompilationFailed`] when any static regex pattern
/// cannot be compiled (which should never happen since all patterns are tested and valid).
fn compile_line_syntax_regexes() -> Result<LineSyntaxRegexes, ParseError> {
    let directed = Regex::new(r"^[A-Za-z0-9]+->[A-Za-z0-9]+:[0-9]+$")
        .map_err(|err| ParseError::RegexCompilationFailed(err.to_string()))?;
    let undirected = Regex::new(r"^[A-Za-z0-9]+-[A-Za-z0-9]+:[0-9]+$")
        .map_err(|err| ParseError::RegexCompilationFailed(err.to_string()))?;
    let two_dimensional = Regex::new(
        r"^[A-Za-z0-9]+:-?[0-9]+,-?[0-9]+=>[A-Za-z0-9]+:-?[0-9]+,-?[0-9]+$",
    )
    .map_err(|err| ParseError::RegexCompilationFailed(err.to_string()))?;

    Ok(LineSyntaxRegexes {
        directed,
        undirected,
        two_dimensional,
    })
}

/// Validates whether a single line matches one supported graph-line syntax.
///
/// # Parameters
///
/// - `line`: Raw text line to validate.
/// - `graph_type`: Detected graph kind for strict, graph-specific validation.
/// - `regexes`: Precompiled regexes used for matching.
///
/// # Returns
///
/// - `true` if the trimmed line fully matches the expected syntax for the current graph type.
/// - `false` otherwise.
///
/// # Notes
///
/// This function only checks lexical format for the currently selected graph
/// type. Semantic validation is handled in higher-level parsing functions.
fn validate_line_syntax(
    line: &str,
    graph_type: &FoundGraphType,
    regexes: &LineSyntaxRegexes,
) -> bool {
    let line = line.trim();
    match graph_type {
        FoundGraphType::D => regexes.directed.is_match(line),
        FoundGraphType::UN => regexes.undirected.is_match(line),
        FoundGraphType::TD => regexes.two_dimensional.is_match(line),
    }
}

/// Returns user-facing syntax guidance for each graph type.
///
/// The returned text is designed to be appended to line-level parser errors so
/// users get both "what failed" and "what shape was expected" in one message.
fn expected_syntax_message(graph_type: &FoundGraphType) -> &'static str {
    match graph_type {
        FoundGraphType::D => {
            "Expected directed syntax '<from>-><to>:<weight>' (example: A->B:5)."
        },
        FoundGraphType::UN => {
            "Expected undirected syntax '<from>-<to>:<weight>' (example: A-B:5)."
        },
        FoundGraphType::TD => {
            "Expected two-dimensional syntax '<from>:x,y=><to>:x,y' (example: A:0,0=>B:4,2)."
        },
    }
}

/// Converts one validated edge line into typed node/weight data.
///
/// # Parameters
///
/// - `line`: The edge line to parse.
/// - `detected_graph_type`: The graph type that determines tokenization rules.
///
/// # Returns
///
/// `Ok((from, to, weight))` where:
/// - `from` and `to` are wrapped in [`NodeType`],
/// - `weight` is wrapped in [`GraphWeightType`],
/// - and `weight` is [`GraphWeightType::NotNecessary`] for two-dimensional parsing.
///
/// # Errors
///
/// Returns:
/// - [`ParseError::InvalidLineSyntax`] when separators or token counts are invalid,
/// - [`ParseError::InvalidWeight`] when a 1D (`D`/`UN`) `u16` weight token cannot be parsed,
/// - [`ParseError::InvalidGraphType`] when no conversion branch is available,
/// - [`ParseError::MissingColon`], [`ParseError::EmptyId`], [`ParseError::InvalidCoordinates`],
///   [`ParseError::InvalidInteger`], or [`ParseError::NodeConstructionFailed`] when parsing a
///   2D (`TD`) endpoint via [`TwoDimensionalNode::from_str`] fails.
///
/// # Weight diagnostics
///
/// One-dimensional graph formats (`D` and `UN`) parse weights as `u16` and map
/// [`std::num::ParseIntError`] through [`InvalidWeightError::from`], distinguishing:
///
/// - non-numeric, empty, or invalid-digit tokens ([`InvalidWeightError::NonNumeric`]),
/// - integer overflow or underflow ([`InvalidWeightError::OutOfRange`]),
/// - and other parser-specific failures ([`InvalidWeightError::UnknownReason`]).
///
/// Note: in the file-input pipeline, [`validate_line_syntax`] runs before this
/// function and rejects non-numeric and negative weight tokens as syntax errors,
/// so only digit-only out-of-range values cause `u16::parse()` to fail during
/// file parsing.
///
/// This is surfaced through [`ParseError::InvalidWeight`] with an inner
/// [`InvalidWeightError`].
///
/// # Examples
///
/// ```text
/// Directed edge line:   A->B:12
/// Undirected edge line: A-B:12
/// 2D edge line:         A:0,0=>B:4,2
/// ```
///
/// # Parsing strategy
///
/// - For one-dimensional graph types (`D`, `UN`): split line by edge separator,
///   then split the right side by `:` to obtain destination and `u16` weight.
/// - For two-dimensional graph type (`TD`): split the line into two serialized
///   coordinate nodes using `=>` and parse each node with
///   [`TwoDimensionalNode::from_str`] specialized to `i32`.
fn convert_line_to_graph_data(
    line: &str,
    detected_graph_type: &FoundGraphType,
) -> Result<(NodeType, NodeType, GraphWeightType), ParseError> {
    match detected_graph_type {
        FoundGraphType::UN | FoundGraphType::D => {
            // One-dimensional formats differ only by separator; downstream extraction is shared.
            let separator = match detected_graph_type {
                FoundGraphType::UN => "-",
                FoundGraphType::D => "->",
                // normally not reachable because the match is already narrowed and syntax is being
                // verified beforehand in the current implementation, but we include a
                // fallback for safety
                _ => return Err(ParseError::InvalidGraphType),
            };

            // Split into `<from>` and `<to>:<weight>`.
            // Validation runs before this conversion, so the separator split is deterministic.
            let first_split_results: Vec<&str> =
                line.trim().split(separator).collect();
            if first_split_results.len() != 2 {
                return Err(ParseError::InvalidLineSyntax);
            }

            // Split destination and weight (`<to>:<weight>`).
            let second_split_results: Vec<&str> =
                first_split_results[1].trim().split(':').collect();
            if second_split_results.len() != 2 {
                return Err(ParseError::InvalidLineSyntax);
            }

            // Build strongly typed node and weight values used by graph insertions.
            let first_node =
                DefaultNode::new(first_split_results[0].to_string());
            let second_node =
                DefaultNode::new(second_split_results[0].to_string());
            let weight: u16 = match second_split_results[1].parse() {
                Ok(w) => w,
                Err(err) => {
                    return Err(ParseError::InvalidWeight(
                        InvalidWeightError::from(err),
                    ));
                },
            };
            Ok((
                NodeType::DefaultNode(first_node),
                NodeType::DefaultNode(second_node),
                GraphWeightType::U16(weight),
            ))
        },
        FoundGraphType::TD => {
            // Split TD lines into exactly two serialized coordinate nodes.
            // `=>` avoids ambiguity with negative coordinate values.
            let initial_split_results: Vec<&str> =
                line.trim().split("=>").collect();
            if initial_split_results.len() != 2 {
                return Err(ParseError::InvalidLineSyntax);
            }

            // Each side must parse as `id:x,y` and can surface detailed ParseError variants.
            let first_node = TwoDimensionalNode::<i32>::from_str(
                initial_split_results[0].trim(),
            )?;
            let second_node = TwoDimensionalNode::<i32>::from_str(
                initial_split_results[1].trim(),
            )?;

            // TD edges derive their own geometric weight later, so no explicit file weight token.
            Ok((
                NodeType::TwoDimensionalNode(first_node),
                NodeType::TwoDimensionalNode(second_node),
                GraphWeightType::NotNecessary,
            ))
        },
    }
}

/// Detects the graph kind from the first input line.
///
/// # Parameters
///
/// - `first_line`: First non-empty line from the input file.
///
/// # Returns
///
/// The inferred [`FoundGraphType`] if the trimmed line is a supported graph header.
///
/// The first line is expected to be a graph-type marker such as `D`, `UN`, or `TD`.
///
/// # Case handling
///
/// Header matching is ASCII case-insensitive (`d`, `un`, `td` are accepted).
///
/// # Errors
///
/// Returns [`ParseError::InvalidHeader`] if the trimmed line is not `D`, `UN`, or `TD`.
fn determine_graph_from_first_line(
    first_line: &str,
) -> Result<FoundGraphType, ParseError> {
    let header = first_line.trim();

    if header.eq_ignore_ascii_case(&DirectedGraph::abbreviation()) {
        Ok(FoundGraphType::D)
    } else if header.eq_ignore_ascii_case(&UndirectedGraph::abbreviation()) {
        Ok(FoundGraphType::UN)
    } else if header.eq_ignore_ascii_case(
        &TwoDimensionalCoordinateGraph::<i32>::abbreviation(),
    ) {
        Ok(FoundGraphType::TD)
    } else {
        Err(ParseError::InvalidHeader(header.to_string()))
    }
}

/// Builds a graph result from raw file text.
///
/// # Parameters
///
/// - `lines`: Full file content as one string.
///
/// # Behavior
///
/// - Trims the input to handle files with leading/trailing whitespace or blank lines.
/// - Detects graph type from the first line (trimmed, ASCII case-insensitive match for `D`, `UN`,
///   or `TD`).
/// - Parses all remaining non-empty lines as edges of that same graph type (blank and
///   whitespace-only lines are ignored).
/// - Trims surrounding whitespace before per-line validation/parsing.
/// - Inserts missing nodes before edge insertion.
/// - Fails with [`ParseError::GraphInsertionFailed`] on duplicate edges or other graph insertion
///   errors.
/// - Returns an error for invalid syntax or incompatible parsed node/weight variants.
///
/// Note: the first line is not inserted as an edge in the resulting graph.
///
/// # Returns
///
/// - `Ok(FileInputGraphResult)` for the graph type declared by the header line.
/// - `Err(ParseError)` when input is empty, malformed, or unsupported.
fn generate_graph_from_file(
    lines: String,
) -> Result<FileInputGraphResult, ParseError> {
    let mut lines_iter = lines.trim().lines();

    // The first line is a mandatory graph-type header (`D`, `UN`, or `TD`).
    let first_line = match lines_iter.next() {
        Some(line) => line,
        None => {
            return Err(ParseError::InvalidDataInput(
                "The specified file is empty!".to_string(),
            ));
        },
    };

    // Parse the remaining lines with the graph-specific builder selected by the header.
    let detected_graph_type = determine_graph_from_first_line(first_line)?;

    match detected_graph_type {
        FoundGraphType::D => {
            let directed_graph = generate_directed_graph_from_file(lines_iter)?;

            Ok(FileInputGraphResult::DirectedGraph(directed_graph))
        },
        FoundGraphType::UN => {
            let undirected_graph =
                generate_undirected_graph_from_file(lines_iter)?;

            Ok(FileInputGraphResult::UndirectedGraph(undirected_graph))
        },
        FoundGraphType::TD => {
            let two_dimensional_coordinate_graph =
                generate_two_dimensional_graph_from_file(lines_iter)?;

            Ok(FileInputGraphResult::TwoDimensionalGraph(
                two_dimensional_coordinate_graph,
            ))
        },
    }
}

/// Builds a directed graph from file lines.
///
/// # Parameters
///
/// - `lines_iter`: An iterator over the lines of the input file, excluding the first line.
///
/// # Returns
///
/// - `Ok(DirectedGraph)` if all non-empty lines are valid and the graph is successfully built.
/// - `Err(ParseError)` if regex setup fails, any line has invalid syntax or cannot be converted
///   (wrapped in [`ParseError::InvalidDataInput`] with the 1-based file line number), or graph
///   insertion fails (wrapped in [`ParseError::GraphInsertionFailed`], including duplicate edges).
///
/// # Behavior details
///
/// - Skips blank and whitespace-only lines.
/// - Validates each non-empty line against directed syntax (`A->B:7`).
/// - Converts each line into two default nodes and one `u16` weight.
/// - Inserts missing nodes before inserting the edge.
/// - Returns [`ParseError::GraphInsertionFailed`] (wrapping
///   [`crate::graph::directed::DirectedGraphInsertionError`]) on insertion errors such as
///   duplicate edges.
fn generate_directed_graph_from_file(
    lines_iter: Lines,
) -> Result<DirectedGraph, ParseError> {
    let mut graph = DirectedGraph::default();

    let graph_type = FoundGraphType::D;

    let syntax_regexes = GRAPH_EDGE_SYNTAX_REGEXES.get_or_try_init(|| {
        compile_line_syntax_regexes().map_err(|err| {
            ParseError::RegexCompilationFailed(format!(
                "Failed to compile line syntax regexes for directed graph parsing: {}",
                err
            ))
        })
    })?;

    for (index, raw_line) in lines_iter.enumerate() {
        // `+2`: zero-based enumerate starts after the header line (file line 1).
        let line_number = index + 2;
        let line = raw_line.trim();

        // Empty lines are tolerated to keep hand-authored files readable.
        if line.is_empty() {
            continue;
        }

        if !validate_line_syntax(line, &graph_type, syntax_regexes) {
            return Err(ParseError::InvalidDataInput(format!(
                "Invalid syntax at line {} ('{}'). {}",
                line_number,
                raw_line,
                expected_syntax_message(&graph_type)
            )));
        }

        let (from, to, weight) = convert_line_to_graph_data(line, &graph_type)
            .map_err(|err| {
                ParseError::InvalidDataInput(format!(
                    "Failed to parse line {} ('{}'): {}",
                    line_number, raw_line, err
                ))
            })?;

        // Conversion returns generic enums; narrow them to directed-compatible payloads.
        let from = match from {
            NodeType::DefaultNode(node) => node,
            _ => {
                // can never happen because the converter only produces DefaultNode for D and UN,
                // but we check anyway
                return Err(ParseError::InvalidDataInput(
                    "Directed graph parsing produced an unexpected node type!"
                        .to_string(),
                ));
            },
        };
        let to = match to {
            NodeType::DefaultNode(node) => node,
            _ => {
                // won't happen for the same reason as above, but we check anyway
                return Err(ParseError::InvalidDataInput(
                    "Directed graph parsing produced an unexpected node type!"
                        .to_string(),
                ));
            },
        };
        let weight = match weight {
            GraphWeightType::U16(value) => value,
            _ => {
                // won't happen for the same reason as above, but we check anyway
                return Err(ParseError::InvalidDataInput(
                    "Directed graph parsing produced an unexpected weight type!".to_string(),
                ));
            },
        };

        graph.insert_node(from.clone());
        graph.insert_node(to.clone());

        if let Some(err) = graph.insert_edge(&from, &to, Some(weight)) {
            return Err(ParseError::GraphInsertionFailed(
                GraphInsertionError::Directed(err),
            ));
        }
    }

    Ok(graph)
}

/// Builds an undirected graph from file lines.
///
/// # Parameters
///
/// - `lines_iter`: Iterator over lines after the graph-type header.
///
/// # Returns
///
/// - `Ok(UndirectedGraph)` when all non-empty lines parse and insert successfully.
/// - `Err(ParseError)` if regex setup fails, any line violates syntax or conversion (wrapped in
///   [`ParseError::InvalidDataInput`] with the 1-based file line number), or graph insertion
///   fails (wrapped in [`ParseError::GraphInsertionFailed`], including duplicate edges).
///
/// # Behavior details
///
/// - Skips blank and whitespace-only lines.
/// - Validates each non-empty line against undirected syntax (`A-B:7`).
/// - Converts each line into two default nodes and one `u16` weight.
/// - Inserts missing nodes before inserting the edge.
/// - Returns [`ParseError::GraphInsertionFailed`] (wrapping
///   [`crate::graph::undirected::UndirectedGraphInsertionError`]) on insertion errors such as
///   duplicate edges (`A-B` and `B-A`).
fn generate_undirected_graph_from_file(
    lines_iter: Lines,
) -> Result<UndirectedGraph, ParseError> {
    let mut graph = UndirectedGraph::default();

    let graph_type = FoundGraphType::UN;

    let syntax_regexes = GRAPH_EDGE_SYNTAX_REGEXES.get_or_try_init(|| {
        compile_line_syntax_regexes().map_err(|err| {
            ParseError::RegexCompilationFailed(format!(
                "Failed to compile line syntax regexes for undirected graph parsing: {}",
                err
            ))
        })
    })?;

    for (index, raw_line) in lines_iter.enumerate() {
        // `+2`: one line offset for zero-based enumerate, one for header line.
        let line_number = index + 2;
        let line = raw_line.trim();

        // Ignore blank lines so files can contain visual separators.
        if line.is_empty() {
            continue;
        }

        if !validate_line_syntax(line, &graph_type, syntax_regexes) {
            return Err(ParseError::InvalidDataInput(format!(
                "Invalid syntax at line {} ('{}'). {}",
                line_number,
                raw_line,
                expected_syntax_message(&graph_type)
            )));
        }

        let (from, to, weight) = convert_line_to_graph_data(line, &graph_type)
            .map_err(|err| {
                ParseError::InvalidDataInput(format!(
                    "Failed to parse line {} ('{}'): {}",
                    line_number, raw_line, err
                ))
            })?;

        // Enforce that converter output matches undirected graph expectations.
        let from = match from {
            NodeType::DefaultNode(node) => node,
            _ => {
                // can never happen because the converter only produces DefaultNode for D and UN,
                // but we check anyway
                return Err(ParseError::InvalidDataInput(
                    "Undirected graph parsing produced an unexpected node type!".to_string(),
                ));
            },
        };
        let to = match to {
            NodeType::DefaultNode(node) => node,
            _ => {
                // -||- same as above
                return Err(ParseError::InvalidDataInput(
                    "Undirected graph parsing produced an unexpected node type!".to_string(),
                ));
            },
        };
        let weight = match weight {
            GraphWeightType::U16(value) => value,
            _ => {
                // won't happen for the same reason as above, but we check anyway
                return Err(ParseError::InvalidDataInput(
                    "Undirected graph parsing produced an unexpected weight type!".to_string(),
                ));
            },
        };

        graph.insert_node(from.clone());
        graph.insert_node(to.clone());

        if let Some(err) = graph.insert_edge(&from, &to, Some(weight)) {
            return Err(ParseError::GraphInsertionFailed(
                GraphInsertionError::Undirected(err),
            ));
        }
    }

    Ok(graph)
}

/// Builds a two-dimensional coordinate graph from file lines.
///
/// # Parameters
///
/// - `lines_iter`: Iterator over lines after the graph-type header.
///
/// # Returns
///
/// - `Ok(TwoDimensionalCoordinateGraph)` when all non-empty lines parse and insert successfully.
/// - `Err(ParseError)` if regex setup fails, syntax validation or node conversion fails (wrapped
///   in [`ParseError::InvalidDataInput`] with the 1-based file line number), or graph insertion
///   fails (wrapped in [`ParseError::GraphInsertionFailed`], including duplicate edges).
///
/// # Behavior details
///
/// - Skips blank and whitespace-only lines.
/// - Validates each non-empty line against TD syntax (`A:0,0=>B:4,2`).
/// - Parses both endpoints as `TwoDimensionalNode<i32>`.
/// - Inserts both endpoint nodes before edge insertion.
/// - Inserts each edge with weight `None` so Euclidean weights are computed from coordinates.
/// - Returns [`ParseError::GraphInsertionFailed`] (wrapping
///   [`crate::graph::two_dimensional::TwoDimensionalGraphInsertionError`]) on insertion errors
///   such as duplicate edges.
fn generate_two_dimensional_graph_from_file(
    lines_iter: Lines,
) -> Result<TwoDimensionalCoordinateGraph, ParseError> {
    let mut graph = TwoDimensionalCoordinateGraph::default();

    let graph_type = FoundGraphType::TD;

    let syntax_regexes = GRAPH_EDGE_SYNTAX_REGEXES.get_or_try_init(|| {
        compile_line_syntax_regexes().map_err(|err| {
            ParseError::RegexCompilationFailed(format!(
                "Failed to compile line syntax regexes for two-dimensional graph parsing: {}",
                err
            ))
        })
    })?;

    for (index, raw_line) in lines_iter.enumerate() {
        // `+2`: parser reports original file line numbers (header occupies line 1).
        let line_number = index + 2;
        let line = raw_line.trim();

        // Ignore blank lines to support grouped TD edge blocks.
        if line.is_empty() {
            continue;
        }

        if !validate_line_syntax(line, &graph_type, syntax_regexes) {
            return Err(ParseError::InvalidDataInput(format!(
                "Invalid syntax at line {} ('{}'). {}",
                line_number,
                raw_line,
                expected_syntax_message(&graph_type)
            )));
        }

        let (node_a, node_b, _) = convert_line_to_graph_data(line, &graph_type)
            .map_err(|err| {
                ParseError::InvalidDataInput(format!(
                    "Failed to parse line {} ('{}'): {}",
                    line_number, raw_line, err
                ))
            })?;

        // TD conversion must return TD node variants only.
        let node_a = match node_a {
            NodeType::TwoDimensionalNode(node) => node,
            _ => {
                // this won't ever happen because the converter is deterministic and only produces
                // TD nodes for TD graph types, but we check anyway
                return Err(ParseError::InvalidDataInput(
                    "Two-dimensional graph parsing produced an unexpected node type!".to_string(),
                ));
            },
        };
        let node_b = match node_b {
            NodeType::TwoDimensionalNode(node) => node,
            _ => {
                // - || -
                return Err(ParseError::InvalidDataInput(
                    "Two-dimensional graph parsing produced an unexpected node type!".to_string(),
                ));
            },
        };

        graph.insert_node(node_a.clone());
        graph.insert_node(node_b.clone());

        if let Some(err) = graph.insert_edge(&node_a, &node_b, None) {
            return Err(ParseError::GraphInsertionFailed(
                GraphInsertionError::TwoDimensional(err),
            ));
        }
    }
    Ok(graph)
}

// ----- Unit tests for file input parsing -----

#[cfg(test)]
mod tests {
    use strum::IntoEnumIterator;

    use crate::{graph::GraphNode, nodes::trait_decl::CoordinatesNode};

    use super::*;

    #[test]
    fn source_for_file_input_error_io_variant_is_io_error() {
        let io_error = std::io::Error::other("test I/O error");
        let file_input_error = FileInputError::Io {
            path: "test_path.txt".to_string(),
            source: io_error,
        };
        assert!(file_input_error.source().is_some());
        let source_error = file_input_error.source().unwrap();
        assert_eq!(source_error.to_string(), "test I/O error");
        assert!(
            source_error
                .downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == std::io::ErrorKind::Other)
        );
    }

    #[test]
    fn source_for_file_input_error_parse_variant_is_parse_error() {
        let parse_error =
            ParseError::InvalidDataInput("test parse error".to_string());
        let file_input_error = FileInputError::Parse {
            file_path: "test_path.txt".to_string(),
            source: parse_error,
        };
        assert!(file_input_error.source().is_some());
        let source_error = file_input_error.source().unwrap();
        assert_eq!(source_error.to_string(), "test parse error");
        assert!(source_error.is::<ParseError>());
    }

    #[test]
    fn display_formats_file_input_error_io_variant() {
        let file_input_error = FileInputError::Io {
            path: "test_path.txt".to_string(),
            source: io::Error::other("disk read failed"),
        };

        assert_eq!(
            file_input_error.to_string(),
            "Failed to read graph file 'test_path.txt': disk read failed"
        );
    }

    #[test]
    fn display_formats_file_input_error_parse_variant() {
        let file_input_error = FileInputError::Parse {
            file_path: "test_path.txt".to_string(),
            source: ParseError::InvalidDataInput("bad syntax".to_string()),
        };

        assert_eq!(
            file_input_error.to_string(),
            "Failed to parse graph from file 'test_path.txt': bad syntax"
        );
    }

    #[test]
    fn correct_edge_line_syntaxes_displayed_for_all_graph_types() {
        // Verify that the expected syntax messages match the documented formats for each graph
        // type. If a new graph type is added, this test will fail and remind the developer to
        // update the expected syntax message function.
        for graph_type in FoundGraphType::iter() {
            let expected_message = expected_syntax_message(&graph_type);
            match graph_type {
                FoundGraphType::D => {
                    assert_eq!(
                        expected_message,
                        "Expected directed syntax '<from>-><to>:<weight>' (example: A->B:5)."
                    );
                },
                FoundGraphType::UN => {
                    assert_eq!(
                        expected_message,
                        "Expected undirected syntax '<from>-<to>:<weight>' (example: A-B:5)."
                    );
                },
                FoundGraphType::TD => {
                    assert_eq!(
                        expected_message,
                        "Expected two-dimensional syntax '<from>:x,y=><to>:x,y' (example: A:0,0=>B:4,2)."
                    );
                },
            }
        }
    }

    #[test]
    fn determine_graph_from_first_line_accepts_case_insensitive_and_trimmed_headers()
     {
        assert!(matches!(
            determine_graph_from_first_line("D"),
            Ok(FoundGraphType::D)
        ));
        assert!(matches!(
            determine_graph_from_first_line("d"),
            Ok(FoundGraphType::D)
        ));
        assert!(matches!(
            determine_graph_from_first_line("UN"),
            Ok(FoundGraphType::UN)
        ));
        assert!(matches!(
            determine_graph_from_first_line("un"),
            Ok(FoundGraphType::UN)
        ));
        assert!(matches!(
            determine_graph_from_first_line("  Un  "),
            Ok(FoundGraphType::UN)
        ));
        assert!(matches!(
            determine_graph_from_first_line("TD"),
            Ok(FoundGraphType::TD)
        ));
        assert!(matches!(
            determine_graph_from_first_line("td"),
            Ok(FoundGraphType::TD)
        ));
        assert!(matches!(
            determine_graph_from_first_line("  Td\t"),
            Ok(FoundGraphType::TD)
        ));
    }

    #[test]
    fn determine_graph_from_first_line_rejects_invalid_and_empty_headers() {
        assert_eq!(
            determine_graph_from_first_line("").err(),
            Some(ParseError::InvalidHeader(String::new()))
        );
        assert_eq!(
            determine_graph_from_first_line("   ").err(),
            Some(ParseError::InvalidHeader(String::new()))
        );
        assert_eq!(
            determine_graph_from_first_line("  XYZ  ").err(),
            Some(ParseError::InvalidHeader("XYZ".to_string()))
        );
        assert_eq!(
            determine_graph_from_first_line("D_extra").err(),
            Some(ParseError::InvalidHeader("D_extra".to_string()))
        );
    }

    #[test]
    fn validate_line_syntax_accepts_valid_lines_for_all_graph_types() {
        let syntax_regexes = compile_line_syntax_regexes()
            .expect("regex compilation should succeed");

        assert!(validate_line_syntax(
            "  Node1->Hub2:12  ",
            &FoundGraphType::D,
            &syntax_regexes
        ));
        assert!(validate_line_syntax(
            "\tAlpha1-Beta2:0\t",
            &FoundGraphType::UN,
            &syntax_regexes
        ));
        assert!(validate_line_syntax(
            "  A1:-3,-4=>B2:10,20  ",
            &FoundGraphType::TD,
            &syntax_regexes
        ));
    }

    #[test]
    fn validate_line_syntax_rejects_invalid_lines_for_all_graph_types() {
        let syntax_regexes = compile_line_syntax_regexes()
            .expect("regex compilation should succeed");

        let invalid_directed = [
            "A-B:5",
            "A->B:-5",
            "node_1->B:5",
            "Station-42->B:5",
            "A -> B:5",
            "A->:5",
        ];
        for line in invalid_directed {
            assert!(
                !validate_line_syntax(
                    line,
                    &FoundGraphType::D,
                    &syntax_regexes
                ),
                "expected directed line '{line}' to be rejected"
            );
        }

        let invalid_undirected =
            ["A->B:5", "A-B|5", "A-B:-5", "node_1-B:5", "A - B:5", "-B:5"];
        for line in invalid_undirected {
            assert!(
                !validate_line_syntax(
                    line,
                    &FoundGraphType::UN,
                    &syntax_regexes
                ),
                "expected undirected line '{line}' to be rejected"
            );
        }

        let invalid_two_dimensional = [
            "A:0,0-B:4,2",
            "A:1.5,2=>B:3,4",
            "A:0=>B:3,4",
            ":0,0=>B:3,4",
            "node_1:0,0=>B:3,4",
            "A:0,0 => B:3,4",
        ];
        for line in invalid_two_dimensional {
            assert!(
                !validate_line_syntax(
                    line,
                    &FoundGraphType::TD,
                    &syntax_regexes
                ),
                "expected TD line '{line}' to be rejected"
            );
        }
    }

    #[test]
    fn convert_line_to_graph_data_parses_valid_directed_line() {
        let (from, to, weight) = convert_line_to_graph_data(
            "  Node1->Hub2:12  ",
            &FoundGraphType::D,
        )
        .expect("valid directed line should convert");

        match (from, to, weight) {
            (
                NodeType::DefaultNode(from),
                NodeType::DefaultNode(to),
                GraphWeightType::U16(weight),
            ) => {
                assert_eq!(from.get_id(), "Node1");
                assert_eq!(to.get_id(), "Hub2");
                assert_eq!(weight, 12);
            },
            _ => panic!("unexpected directed conversion output"),
        }
    }

    #[test]
    fn convert_line_to_graph_data_parses_valid_undirected_line() {
        let (from, to, weight) =
            convert_line_to_graph_data("  A1-B2:7  ", &FoundGraphType::UN)
                .expect("valid undirected line should convert");

        match (from, to, weight) {
            (
                NodeType::DefaultNode(from),
                NodeType::DefaultNode(to),
                GraphWeightType::U16(weight),
            ) => {
                assert_eq!(from.get_id(), "A1");
                assert_eq!(to.get_id(), "B2");
                assert_eq!(weight, 7);
            },
            _ => panic!("unexpected undirected conversion output"),
        }
    }

    #[test]
    fn convert_line_to_graph_data_parses_valid_two_dimensional_line() {
        let (from, to, weight) = convert_line_to_graph_data(
            "  A:-3,4=>B:5,-6  ",
            &FoundGraphType::TD,
        )
        .expect("valid TD line should convert");

        match (from, to, weight) {
            (
                NodeType::TwoDimensionalNode(from),
                NodeType::TwoDimensionalNode(to),
                GraphWeightType::NotNecessary,
            ) => {
                assert_eq!(from.get_id(), "A");
                assert_eq!(from.get_x(), -3);
                assert_eq!(from.get_y(), 4);
                assert_eq!(to.get_id(), "B");
                assert_eq!(to.get_x(), 5);
                assert_eq!(to.get_y(), -6);
            },
            _ => panic!("unexpected TD conversion output"),
        }
    }

    #[test]
    fn converting_directed_graph_source_file_edge_line_with_invalid_first_separator_produces_line_syntax_error()
     {
        let result = convert_line_to_graph_data("A-B:5", &FoundGraphType::D);
        assert!(matches!(result, Err(ParseError::InvalidLineSyntax)));
    }

    #[test]
    fn converting_undirected_graph_source_file_edge_line_with_invalid_second_separator_produces_line_syntax_error()
     {
        let result = convert_line_to_graph_data("A-B|5", &FoundGraphType::UN);
        assert!(matches!(result, Err(ParseError::InvalidLineSyntax)));
    }

    #[test]
    fn converting_two_dimensional_graph_source_file_edge_line_with_invalid_coordinate_separator_produces_line_syntax_error()
     {
        let result =
            convert_line_to_graph_data("A:0,0-B:4,2", &FoundGraphType::TD);
        assert!(matches!(result, Err(ParseError::InvalidLineSyntax)));
    }

    #[test]
    fn convert_line_to_graph_data_rejects_extra_separators_with_line_syntax_error()
     {
        assert!(matches!(
            convert_line_to_graph_data("A->B->C:5", &FoundGraphType::D),
            Err(ParseError::InvalidLineSyntax)
        ));
        assert!(matches!(
            convert_line_to_graph_data("A-B-C:5", &FoundGraphType::UN),
            Err(ParseError::InvalidLineSyntax)
        ));
        assert!(matches!(
            convert_line_to_graph_data("A->B:5:6", &FoundGraphType::D),
            Err(ParseError::InvalidLineSyntax)
        ));
    }

    #[test]
    fn convert_line_to_graph_data_rejects_invalid_weights() {
        let non_numeric_cases = [
            ("A->B:abc", FoundGraphType::D),
            ("A->B:", FoundGraphType::D),
            ("A->B:-5", FoundGraphType::D),
            ("A-B:abc", FoundGraphType::UN),
        ];
        for (line, graph_type) in non_numeric_cases {
            assert!(
                matches!(
                    convert_line_to_graph_data(line, &graph_type),
                    Err(ParseError::InvalidWeight(
                        InvalidWeightError::NonNumeric(_)
                    ))
                ),
                "expected NonNumeric weight error for '{line}'"
            );
        }

        let overflow_cases = [
            ("A->B:65536", FoundGraphType::D),
            ("A-B:65536", FoundGraphType::UN),
        ];
        for (line, graph_type) in overflow_cases {
            assert!(
                matches!(
                    convert_line_to_graph_data(line, &graph_type),
                    Err(ParseError::InvalidWeight(
                        InvalidWeightError::OutOfRange(_)
                    ))
                ),
                "expected OutOfRange weight error for '{line}'"
            );
        }
    }

    #[test]
    fn convert_line_to_graph_data_propagates_two_dimensional_node_parse_errors()
    {
        assert!(matches!(
            convert_line_to_graph_data("A0,0=>B:3,4", &FoundGraphType::TD),
            Err(ParseError::MissingColon)
        ));
        assert!(matches!(
            convert_line_to_graph_data("A:0,0=>:3,4", &FoundGraphType::TD),
            Err(ParseError::EmptyId)
        ));
        assert!(matches!(
            convert_line_to_graph_data("A:0=>B:3,4", &FoundGraphType::TD),
            Err(ParseError::InvalidCoordinates)
        ));
        assert!(matches!(
            convert_line_to_graph_data("A:abc,0=>B:3,4", &FoundGraphType::TD),
            Err(ParseError::InvalidInteger)
        ));
    }
}
