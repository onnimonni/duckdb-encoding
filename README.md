**ARCHIVED: THIS was my first duckdb-extension to learn how to extend duckdb!**
**I realized later that this kind of encoding is better to do directly in the web crawler instead than DuckDB**
**See more in: https://github.com/midwork-finds-jobs/duckdb-crawler**

# Encoding Extension for DuckDB

A DuckDB extension for text encoding detection and conversion, written in pure Rust using the DuckDB C Extension API. This extension automatically detects character encodings and converts text to UTF-8, enabling DuckDB to work with non-UTF-8 encoded data.

## Features

- **Automatic Encoding Detection**: Automatically detect character encodings from text data
- **UTF-8 Conversion**: Convert text from various encodings to UTF-8 for DuckDB compatibility
- **Hex Escape Sequence Support**: Parse hex-encoded strings (like `\x5B\x7B...`)
- **Multiple Encoding Support**: Support for Windows-1252, Windows-1251, Windows-1250, Shift_JIS, GB18030, EUC-KR, ISO-8859-15, ISO-8859-2, and more
- **Pure Rust Implementation**: No DuckDB build or C++ code required
- **NULL-safe**: Returns NULL on errors instead of throwing exceptions

## Installation

### Building from Source

#### Prerequisites

- Rust toolchain
- Python 3
- Python 3 venv
- Make
- Git

Installation varies by platform:
- **Linux**: Usually pre-installed or available through package manager
- **macOS**: Install via [Homebrew](https://formulae.brew.sh/)
- **Windows**: Install via [Chocolatey](https://community.chocolatey.org/)

#### Building

1. Configure the build environment:
```shell
make configure
```

2. Build the extension:
```shell
make debug    # For debug build
make release  # For release build
```

The extension will be output to:
- Debug: `build/debug/extension/encoding/encoding.duckdb_extension`
- Release: `build/release/extension/encoding/encoding.duckdb_extension`

### Running the Extension

Start DuckDB with the `-unsigned` flag to load local extensions:

```shell
duckdb -unsigned
```

Load the extension:

```sql
LOAD './build/release/encoding.duckdb_extension';
```

## Functions

### `force_utf8_encoding(input_text)`

Forces text with potentially mixed or unknown encoding to UTF-8. Handles hex-encoded byte sequences and attempts automatic encoding detection.

**Parameters:**
- `input_text` (VARCHAR): Text that may contain encoded bytes (like '\x5B\x7B...')

**Returns:** VARCHAR - The text converted to UTF-8, or NULL on error

**Examples:**
```sql
-- Convert hex-encoded JSON with French characters
SELECT force_utf8_encoding('\x5B\x7B\x22Langue\x22\x3A\x5B\x22Fran\xE7ais\x22,\x22English\x22\x5D\x7D\x5D') as utf8_text;
-- Returns: [{"Langue":["Français","English"]}]

-- Use with json() function to parse converted text
SELECT json(force_utf8_encoding('\x5B\x7B\x22Langue\x22\x3A\x5B\x22Fran\xE7ais\x22,\x22English\x22\x5D\x7D\x5D')) as parsed_json;
-- Returns: [{"Langue":["Français","English"]}]

-- Convert simple hex-encoded text
SELECT force_utf8_encoding('\x48\x65\x6C\x6C\x6F') as text;
-- Returns: Hello

-- Handle regular UTF-8 text (pass-through)
SELECT force_utf8_encoding('Hello World') as text;
-- Returns: Hello World

-- Mixed hex and regular characters
SELECT force_utf8_encoding('Hello \x57\x6F\x72\x6C\x64') as text;
-- Returns: Hello World
```

### `detect_encoding(input_text)`

Detects the likely encoding of input text and returns the encoding name.

**Parameters:**
- `input_text` (VARCHAR): Text that may contain encoded bytes

**Returns:** VARCHAR - The detected encoding name, or NULL on error

**Examples:**
```sql
-- Detect encoding of regular UTF-8 text
SELECT detect_encoding('Hello World') as encoding;
-- Returns: utf-8

-- Detect encoding of hex-encoded text
SELECT detect_encoding('\x48\x65\x6C\x6C\x6F') as encoding;
-- Returns: windows-1252 (or similar)

-- Detect encoding of French text with Windows-1252 encoding
SELECT detect_encoding('\x5B\x7B\x22Langue\x22\x3A\x5B\x22Fran\xE7ais\x22,\x22English\x22\x5D\x7D\x5D') as encoding;
-- Returns: windows-1252
```

## Usage Examples

### Basic Encoding Conversion

```sql
-- Convert encoded data to UTF-8 for JSON parsing
SELECT json(force_utf8_encoding('\x5B\x7B\x22test\x22\x3A\x22value\x22\x7D\x5D')) as data;

-- Convert and process in WHERE clause
SELECT * FROM documents
WHERE json_extract(force_utf8_encoding(raw_data), '$.language') = 'français';

-- Batch convert multiple encoded strings
SELECT
    id,
    force_utf8_encoding(encoded_text) as clean_text
FROM raw_data_table
WHERE force_utf8_encoding(encoded_text) IS NOT NULL;
```

### Encoding Detection and Analysis

```sql
-- Analyze encoding distribution in your data
SELECT
    detect_encoding(raw_text) as encoding,
    COUNT(*) as count
FROM documents
GROUP BY detect_encoding(raw_text)
ORDER BY count DESC;

-- Find records that need encoding conversion
SELECT *
FROM documents
WHERE detect_encoding(raw_text) != 'utf-8'
AND detect_encoding(raw_text) IS NOT NULL;

-- Convert only non-UTF-8 encoded text
SELECT
    id,
    CASE
        WHEN detect_encoding(raw_text) = 'utf-8' THEN raw_text
        ELSE force_utf8_encoding(raw_text)
    END as normalized_text
FROM documents;
```

### Working with Different Data Sources

```sql
-- Process data from legacy systems with unknown encoding
SELECT
    source_system,
    force_utf8_encoding(legacy_data) as clean_data,
    detect_encoding(legacy_data) as original_encoding
FROM legacy_imports
WHERE force_utf8_encoding(legacy_data) IS NOT NULL;

-- Convert hex-encoded log data
SELECT
    timestamp,
    force_utf8_encoding(hex_message) as readable_message
FROM log_entries
WHERE hex_message LIKE '\x%';

-- Handle mixed encoding scenarios
SELECT
    document_id,
    force_utf8_encoding(title) as clean_title,
    force_utf8_encoding(content) as clean_content
FROM mixed_encoding_documents;
```

## Problem Solved

This extension solves a common issue when working with text data from various sources:

**Before (DuckDB built-in decode fails):**
```sql
SELECT json(decode('\x5B\x7B\x22Langue\x22\x3A\x5B\x22Fran\xE7ais\x22,\x22English\x22\x5D\x7D\x5D'));
-- Error: Failure in decode: could not convert blob to UTF8 string,
-- the blob contained invalid UTF8 characters
```

**After (with encoding extension):**
```sql
SELECT json(force_utf8_encoding('\x5B\x7B\x22Langue\x22\x3A\x5B\x22Fran\xE7ais\x22,\x22English\x22\x5D\x7D\x5D')) as json;
-- Returns: [{"Langue":["Français","English"]}]
```

## Testing

The extension uses SQLLogicTest format for testing with the DuckDB Python client.

Run tests with:

```shell
make test_debug    # Test debug build
make test_release  # Test release build
```

### Testing with Different DuckDB Versions

```shell
make clean_all
DUCKDB_TEST_VERSION=v1.3.2 make configure
make debug
make test_debug
```

## Development

### Project Structure

- `src/lib.rs`: Main extension code with encoding detection and conversion implementations
- `test/sql/encoding.test`: SQLLogicTest test suite
- `Makefile`: Build configuration
- `Cargo.toml`: Rust dependencies and package configuration

### Architecture

The extension implements two scalar functions using the `VScalar` trait:

1. **ForceUtf8Encoding**: Encoding detection and UTF-8 conversion
   - Handles hex escape sequences (like `\x5B\x7B...`)
   - Automatically detects encoding from byte sequences
   - Supports multiple common encodings
   - Returns UTF-8 string or NULL on error

2. **DetectEncoding**: Encoding detection only
   - Returns the name of the detected encoding
   - Uses heuristic approach with common encoding patterns
   - Supports the same encodings as ForceUtf8Encoding

Both functions:
- Implement vectorized processing for efficiency
- Use the `encoding_rs` crate for reliable encoding detection and conversion
- Process inputs in batches for performance
- Handle NULL inputs gracefully
- Return NULL on errors rather than throwing exceptions

### Supported Encodings

The extension automatically detects and converts from these encodings:
- **UTF-8**: Already valid UTF-8 (pass-through)
- **Windows-1252**: Very common for Western text
- **Windows-1251**: Cyrillic text
- **Windows-1250**: Central European text
- **Shift_JIS**: Japanese text
- **GB18030**: Chinese text
- **EUC-KR**: Korean text
- **ISO-8859-15**: Latin-9 (with Euro sign)
- **ISO-8859-2**: Latin-2

### Configuration

- **Extension Name**: `encoding`
- **DuckDB Version**: v1.4.1 (defined in Makefile)
- **Rust Edition**: 2021
- **Uses Unstable C API**: Yes (`USE_UNSTABLE_C_API=1` in Makefile)
- **Library Type**: cdylib (native dynamic library)

## Known Issues

- Extensions may fail to load on Windows with Python 3.11 (use Python 3.12)
- Invalid hex escape sequences return NULL rather than throwing exceptions
- Encoding detection uses heuristics and may not be 100% accurate for ambiguous cases

## CI/CD

The project uses DuckDB's extension-ci-tools (v1.4.0) for automated builds across multiple platforms via GitHub Actions.

## License

This project follows the DuckDB extension template structure.

## Contributing

Contributions are welcome! Please ensure all tests pass before submitting pull requests.
