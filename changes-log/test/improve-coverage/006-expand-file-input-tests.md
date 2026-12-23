# 006 — Expand File Input Test Suite

**Date**: 2026-12-24
**Tool**: Antigravity

## Overview

Implemented all 25 reviewed test additions and improvements for the `file_input` feature across integration and unit tests, without modifying any production code. Integration tests increased from 19 to 36 and lib unit tests from 23 to 35 (all passing).

## Affected Areas

- `tests/file_input_integration.rs`: Added edge-case, boundary, cross-format, reversed-edge, CRLF/whitespace, header-only, non-UTF-8 I/O, negative-coordinate, alphanumeric-ID, and line-number tests; renamed two misleading tests; strengthened graph node/coordinate/edge/weight assertions; standardized structured `FileInputError`/`ParseError` assertions with path checks; removed redundant `assert!(matches!(...))` calls before `match`.
- `src/data_input/file/file_input.rs` (`#[cfg(test)] mod tests` only): Added `FileInputError::Display`, `determine_graph_from_first_line`, `validate_line_syntax` (positive and negative), and `convert_line_to_graph_data` (happy-path, extra-separator, weight-error, and TD node-error propagation) unit tests; decoupled `validate_line_syntax` from the existing `converting_*` unit tests.
- `diary/test/improve-coverage/006-expand-file-input-tests.md`: Added AI diary entry.
- `changes-log/test/improve-coverage/006-expand-file-input-tests.md`: Added paired changes-log entry.

## Validation

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --all-targets --all-features -- -D warnings`: passed.
- `cargo build --workspace --all-targets --locked`: passed.
- `cargo test --workspace --all-targets --locked`: passed (35 lib unit tests, 36 `file_input_integration` tests, all other integration tests passing).
- `cargo test --workspace --doc --locked`: passed (123 doctests).
- `cargo llvm-cov --workspace --all-features --all-targets --summary-only --fail-under-lines 85`: exited with status 1 because total workspace line coverage on this branch is 72.47% (`data_input/file/file_input.rs` itself rose to 88.83% line coverage, with all 63 missed lines being unreachable defensive branches).
