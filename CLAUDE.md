# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

This is a DuckDB extension called "encoding" that provides text encoding detection and UTF-8 conversion functionality. It's built using Rust and the DuckDB C Extension API, using the experimental DuckDB Rust extension template that requires no DuckDB build or C/C++ code.

### Extension Functions

The extension provides two scalar functions:

1. **`force_utf8_encoding(input_text)`**: Takes a mandatory `input_text` VARCHAR containing text that may be encoded (including hex escape sequences like '\x5B\x7B...'). Returns the text converted to UTF-8 as a VARCHAR, or NULL on error. Automatically detects encoding from common encodings like Windows-1252, Windows-1251, etc.

2. **`detect_encoding(input_text)`**: Takes a mandatory `input_text` VARCHAR containing text that may be encoded. Returns the detected encoding name as a VARCHAR (e.g., 'utf-8', 'windows-1252'), or NULL on error.

All functions return NULL on errors rather than throwing exceptions.

## Build System

The project uses a Make-based build system that wraps cargo and DuckDB extension tooling:

### Initial Setup
```bash
make configure
```
This sets up a Python venv with DuckDB and the test runner, and determines the compilation platform.

### Building
- **Debug build**: `make debug`
- **Release build**: `make release`

Debug builds output to `target/debug/` and are then transformed into loadable extensions in `build/debug/extension/encoding/`.
Release builds use LTO and strip symbols (see Cargo.toml profile).

### Testing
- **Debug tests**: `make test_debug` or `make test`
- **Release tests**: `make test_release`

Tests are written in SQLLogicTest format in `test/sql/encoding.test`.

### Testing with Different DuckDB Versions
```bash
make clean_all
DUCKDB_TEST_VERSION=v1.3.2 make configure
make debug
make test_debug
```

### Cleaning
- **Clean build artifacts**: `make clean`
- **Clean everything including venv**: `make clean_all`

## Architecture

### Extension Entry Point
The extension uses the `#[duckdb_entrypoint_c_api]` macro (from duckdb-loadable-macros) to define the entry point in `src/lib.rs`. The extension registers two scalar functions on load.

### Scalar Functions
Scalar functions are implemented using the `ScalarFunction` and `ScalarFunctionSet` types from the duckdb-rs crate:

1. **Function Definition**: Each function is defined using `ScalarFunction::new()` with:
   - Input parameter type (VARCHAR for both functions)
   - Return type (VARCHAR for both functions)
   - VScalar implementation for the function logic

2. **Vectorized Execution**: The VScalar implementations process entire input vectors at once:
   - `ForceUtf8Encoding`: Processes text strings in batches, detecting encoding and converting to UTF-8
   - `DetectEncoding`: Processes text strings in batches, returning detected encoding names
   - Both functions handle NULL inputs and set NULL outputs on errors

3. **String Handling**: Custom helper functions convert between DuckDB's `duckdb_string_t` and Rust `String` types

### Encoding Detection and Conversion Implementation

The extension uses the `encoding_rs` crate for encoding detection and conversion:

- **Encoding Detection**: `detect_encoding()` tries common encodings in order of likelihood: Windows-1252, Windows-1251, Windows-1250, Shift_JIS, GB18030, EUC-KR, ISO-8859-15, ISO-8859-2
- **UTF-8 Conversion**: `force_utf8_encoding()` first detects encoding then converts to UTF-8 using the detected encoding
- **Hex Escape Parsing**: Both functions can parse hex escape sequences (like '\x5B\x7B...') into byte arrays before encoding detection

Key implementation details:
- Hex escape sequence validation and parsing in `force_utf8_encoding_string()`
- Automatic encoding detection using heuristics (tries each encoding and checks for decode errors)
- UTF-8 passthrough for already valid UTF-8 text
- The vectorized functions process entire input batches for performance
- Errors return NULL rather than propagating exceptions
- Mixed hex and regular character support

### Dependencies
- `duckdb` (v1.4.1) with "vtab-loadable" and "vscalar" features
- `duckdb-loadable-macros` (v0.1.11) for entry point macros
- `libduckdb-sys` (v1.4.1) with "loadable-extension" feature
- `encoding_rs` (v0.8) for encoding detection and conversion

### Configuration
- **DuckDB target version**: v1.4.1 (defined in Makefile)
- **Uses unstable C API**: Yes (`USE_UNSTABLE_C_API=1` in Makefile)
- **Extension name**: "encoding" (Makefile and Cargo.toml)
- **Rust edition**: 2021
- **Library type**: cdylib (native dynamic library)

## Running the Extension Locally

```bash
duckdb -unsigned
```

Then in DuckDB:
```sql
LOAD './build/debug/extension/encoding/encoding.duckdb_extension';
SELECT force_utf8_encoding('\x5B\x7B\x22Langue\x22\x3A\x5B\x22Fran\xE7ais\x22,\x22English\x22\x5D\x7D\x5D');
SELECT detect_encoding('\x5B\x7B\x22Langue\x22\x3A\x5B\x22Fran\xE7ais\x22,\x22English\x22\x5D\x7D\x5D');
```

## CI/CD

The project uses DuckDB's extension-ci-tools (v1.4.0) via GitHub Actions. The main distribution pipeline builds binaries for multiple platforms (excluding wasm_mvp, wasm_eh, wasm_threads, and linux_amd64_musl).

The workflow is defined in `.github/workflows/MainDistributionPipeline.yml`.

## Known Issues

- Extensions may fail to load on Windows with Python 3.11 (use Python 3.12)
- Encoding detection uses heuristics and may not be 100% accurate for ambiguous cases
- Invalid hex escape sequences return NULL rather than throwing exceptions

# important-instruction-reminders
Do what has been asked; nothing more, nothing less.
NEVER create files unless they're absolutely necessary for achieving your goal.
ALWAYS prefer editing an existing file to creating a new one.
NEVER proactively create documentation files (*.md) or README files. Only create documentation files if explicitly requested by the User.


      IMPORTANT: this context may or may not be relevant to your tasks. You should not respond to this context unless it is highly relevant to your task.