extern crate duckdb;
extern crate duckdb_loadable_macros;
extern crate libduckdb_sys;

use duckdb::{
    core::{DataChunkHandle, LogicalTypeHandle, LogicalTypeId, Inserter},
    types::DuckString,
    vscalar::{ScalarFunctionSignature, VScalar},
    vtab::arrow::WritableVector,
    Connection, Result, ffi,
};
use libduckdb_sys::duckdb_string_t;
use duckdb_loadable_macros::duckdb_entrypoint_c_api;
use std::error::Error;
use encoding_rs::{WINDOWS_1252, UTF_8};

/// Attempts to detect the encoding of a byte sequence by trying common encodings
///
/// # Arguments
/// * `bytes` - The byte sequence to detect encoding for
///
/// # Returns
/// * `&'static Encoding` - The detected encoding (UTF-8 if detection fails)
///
/// This function uses a heuristic approach to detect encoding by trying to decode
/// the byte sequence with various common encodings and checking for validity.
fn detect_encoding(bytes: &[u8]) -> &'static encoding_rs::Encoding {
    // First check if it's already valid UTF-8
    if std::str::from_utf8(bytes).is_ok() {
        return UTF_8;
    }

    // List of common encodings to try, ordered by likelihood
    let encodings_to_try = [
        WINDOWS_1252,     // Very common for Western text, also covers Latin-1 range
        encoding_rs::WINDOWS_1251, // Cyrillic
        encoding_rs::WINDOWS_1250, // Central European
        encoding_rs::SHIFT_JIS,    // Japanese
        encoding_rs::GB18030,      // Chinese
        encoding_rs::EUC_KR,       // Korean
        encoding_rs::ISO_8859_15,  // Latin-9 (with Euro sign)
        encoding_rs::ISO_8859_2,   // Latin-2
    ];

    for &encoding in &encodings_to_try {
        let (_, _, had_errors) = encoding.decode(bytes);

        // If decoding succeeded without errors and produces valid-looking text
        if !had_errors {
            // Additional heuristics could be added here:
            // - Check for common character patterns
            // - Validate against expected content

            // For now, if it decodes without errors, we'll use this encoding
            return encoding;
        }
    }

    // If all else fails, fall back to WINDOWS_1252 (most permissive)
    WINDOWS_1252
}

/// Converts a potentially encoded string to UTF-8
///
/// # Arguments
/// * `input` - String that may contain encoded bytes (like '\x5B\x7B...')
///
/// # Returns
/// * `Result<String, Box<dyn Error>>` - UTF-8 string or error
///
/// This function handles hex-encoded strings (starting with \x) and attempts
/// to detect and convert the encoding to UTF-8.
fn force_utf8_encoding_string(input: &str) -> std::result::Result<String, Box<dyn Error>> {
    let input = input.trim();

    // Check if this looks like a hex-encoded string
    if input.contains("\\x") {
        // Parse hex escape sequences
        let mut bytes = Vec::new();
        let mut chars = input.chars().peekable();

        while let Some(ch) = chars.next() {
            if ch == '\\' && chars.peek() == Some(&'x') {
                chars.next(); // consume 'x'

                // Read the next two hex digits
                let hex_str: String = chars.by_ref().take(2).collect();
                if hex_str.len() == 2 {
                    match u8::from_str_radix(&hex_str, 16) {
                        Ok(byte) => bytes.push(byte),
                        Err(_) => return Err(format!("Invalid hex sequence: \\x{}", hex_str).into()),
                    }
                } else {
                    return Err("Incomplete hex escape sequence".into());
                }
            } else {
                // Regular character - convert to UTF-8 bytes
                let mut buf = [0; 4];
                let char_bytes = ch.encode_utf8(&mut buf).as_bytes();
                bytes.extend_from_slice(char_bytes);
            }
        }

        // Now detect encoding and convert to UTF-8
        let detected_encoding = detect_encoding(&bytes);
        let (utf8_string, _, had_errors) = detected_encoding.decode(&bytes);

        if had_errors {
            return Err(format!("Failed to decode bytes using detected encoding: {}", detected_encoding.name()).into());
        }

        Ok(utf8_string.into_owned())
    } else {
        // Input doesn't contain hex escapes, just return as-is
        Ok(input.to_string())
    }
}

/// Encoding conversion scalar function
///
/// Forces text with potentially mixed or unknown encoding to UTF-8.
/// Handles hex-encoded byte sequences (like '\x5B\x7B...') and attempts
/// automatic encoding detection.
///
/// # Arguments
/// * `input_text` - A VARCHAR containing text that may be encoded
///
/// # Returns
/// * VARCHAR - The text converted to UTF-8, or NULL on error
///
/// # Examples
/// ```sql
/// -- Force hex-encoded text to UTF-8
/// SELECT force_utf8_encoding('\x5B\x7B\x22Langue\x22\x3A\x5B\x22Fran\xE7ais\x22,\x22English\x22\x5D\x7D\x5D') as utf8_text;
/// -- Returns: [{"Langue":["Français","English"]}]
///
/// -- Handle regular text (pass-through)
/// SELECT force_utf8_encoding('Hello World') as utf8_text;
/// -- Returns: Hello World
/// ```
struct ForceUtf8Encoding;

impl VScalar for ForceUtf8Encoding {
    type State = ();

    unsafe fn invoke(
        _state: &Self::State,
        input: &mut DataChunkHandle,
        output: &mut dyn WritableVector,
    ) -> std::result::Result<(), Box<dyn Error>> {
        let size = input.len();
        let input_vector = input.flat_vector(0);
        let mut output_vector = output.flat_vector();

        // Get input strings
        let values = input_vector.as_slice_with_len::<duckdb_string_t>(size);

        for i in 0..size {
            if input_vector.row_is_null(i as u64) {
                output_vector.set_null(i);
                continue;
            }

            let mut duck_string = values[i];
            let input_text = DuckString::new(&mut duck_string).as_str();

            match force_utf8_encoding_string(&input_text) {
                Ok(utf8_result) => {
                    output_vector.insert(i, &utf8_result);
                }
                Err(_) => {
                    // On error, return NULL
                    output_vector.set_null(i);
                }
            }
        }

        Ok(())
    }

    fn signatures() -> Vec<ScalarFunctionSignature> {
        vec![ScalarFunctionSignature::exact(
            vec![LogicalTypeHandle::from(LogicalTypeId::Varchar)],
            LogicalTypeHandle::from(LogicalTypeId::Varchar),
        )]
    }
}

/// Encoding detection scalar function
///
/// Detects the likely encoding of input text and returns the encoding name.
///
/// # Arguments
/// * `input_text` - A VARCHAR containing text that may be encoded
///
/// # Returns
/// * VARCHAR - The detected encoding name, or NULL on error
///
/// # Examples
/// ```sql
/// -- Detect encoding of hex-encoded text
/// SELECT detect_encoding('\x5B\x7B\x22Langue\x22\x3A\x5B\x22Fran\xE7ais\x22,\x22English\x22\x5D\x7D\x5D') as encoding;
/// -- Returns: windows-1252
///
/// -- Detect encoding of UTF-8 text
/// SELECT detect_encoding('Hello World') as encoding;
/// -- Returns: utf-8
/// ```
struct DetectEncoding;

impl VScalar for DetectEncoding {
    type State = ();

    unsafe fn invoke(
        _state: &Self::State,
        input: &mut DataChunkHandle,
        output: &mut dyn WritableVector,
    ) -> std::result::Result<(), Box<dyn Error>> {
        let size = input.len();
        let input_vector = input.flat_vector(0);
        let mut output_vector = output.flat_vector();

        // Get input strings
        let values = input_vector.as_slice_with_len::<duckdb_string_t>(size);

        for i in 0..size {
            if input_vector.row_is_null(i as u64) {
                output_vector.set_null(i);
                continue;
            }

            let mut duck_string = values[i];
            let mut duck_str = DuckString::new(&mut duck_string);
            let input_text = duck_str.as_str().trim().to_string();

            // Parse hex-encoded bytes if present
            if input_text.contains("\\x") {
                let mut bytes = Vec::new();
                let mut chars = input_text.chars().peekable();

                let mut valid_hex = true;
                while let Some(ch) = chars.next() {
                    if ch == '\\' && chars.peek() == Some(&'x') {
                        chars.next(); // consume 'x'

                        // Read the next two hex digits
                        let hex_str: String = chars.by_ref().take(2).collect();
                        if hex_str.len() == 2 {
                            match u8::from_str_radix(&hex_str, 16) {
                                Ok(byte) => bytes.push(byte),
                                Err(_) => {
                                    valid_hex = false;
                                    break;
                                }
                            }
                        } else {
                            valid_hex = false;
                            break;
                        }
                    } else {
                        // Regular character - convert to UTF-8 bytes
                        let mut buf = [0; 4];
                        let char_bytes = ch.encode_utf8(&mut buf).as_bytes();
                        bytes.extend_from_slice(char_bytes);
                    }
                }

                if valid_hex {
                    let detected_encoding = detect_encoding(&bytes);
                    output_vector.insert(i, detected_encoding.name());
                } else {
                    output_vector.set_null(i);
                }
            } else {
                // Regular text - assume UTF-8
                if std::str::from_utf8(input_text.as_bytes()).is_ok() {
                    output_vector.insert(i, UTF_8.name());
                } else {
                    // Try to detect encoding of raw bytes
                    let detected_encoding = detect_encoding(input_text.as_bytes());
                    output_vector.insert(i, detected_encoding.name());
                }
            }
        }

        Ok(())
    }

    fn signatures() -> Vec<ScalarFunctionSignature> {
        vec![ScalarFunctionSignature::exact(
            vec![LogicalTypeHandle::from(LogicalTypeId::Varchar)],
            LogicalTypeHandle::from(LogicalTypeId::Varchar),
        )]
    }
}

#[duckdb_entrypoint_c_api]
unsafe fn extension_entrypoint(con: Connection) -> Result<(), Box<dyn Error>> {
    con.register_scalar_function::<ForceUtf8Encoding>("force_utf8_encoding")?;
    con.register_scalar_function::<DetectEncoding>("detect_encoding")?;
    Ok(())
}