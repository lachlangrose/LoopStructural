//! A small reader of the ASCII VTK XML files that the writer makes.
//!
//! The reader is for tests only. It has no XML crate. It splits the text into tags
//! and reads the `DataArray` elements one by one.

use loop_io_core::{Association, DataArray, Values};

/// The data of a `.vtp` file.
pub struct ReadPoly {
    /// The points of the `Points` array.
    pub vertices: Vec<[f64; 3]>,
    /// The triangles, made from `connectivity` and `offsets`.
    pub triangles: Vec<[u32; 3]>,
    /// The value of `NumberOfPolys` of the `Piece` tag.
    pub cell_count: usize,
    /// The value of `NumberOfPoints` of the `Piece` tag.
    pub point_count: usize,
    /// The name given by `Normals` of the `PointData` tag, if any.
    pub normals_name: Option<String>,
    /// The arrays of `PointData` and `CellData`.
    pub arrays: Vec<DataArray>,
}

/// The data of a `.vti` file.
pub struct ReadImage {
    /// The `WholeExtent` values.
    pub extent: [i64; 6],
    /// The `Extent` values of the `Piece` tag.
    pub piece_extent: [i64; 6],
    /// The `Origin` values.
    pub origin: [f64; 3],
    /// The `Spacing` values.
    pub spacing: [f64; 3],
    /// The arrays of `CellData`.
    pub arrays: Vec<DataArray>,
}

/// One tag with the text that follows it.
struct Token {
    tag: String,
    text: String,
}

fn tokens(xml: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        let end = after.find('>').expect("a tag has no end");
        let tag = after[..end].to_string();
        let tail = &after[end + 1..];
        let next = tail.find('<').unwrap_or(tail.len());
        out.push(Token {
            tag,
            text: tail[..next].to_string(),
        });
        rest = &tail[next..];
    }
    out
}

/// The value of the attribute `key` in `tag`, with the XML escapes undone.
pub fn attribute(tag: &str, key: &str) -> Option<String> {
    let pattern = format!(" {key}=\"");
    let start = tag.find(&pattern)? + pattern.len();
    let end = tag[start..].find('"')?;
    let raw = &tag[start..start + end];
    Some(
        raw.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&amp;", "&"),
    )
}

fn required(tag: &str, key: &str) -> String {
    attribute(tag, key).unwrap_or_else(|| panic!("tag '{tag}' has no attribute '{key}'"))
}

fn numbers<T: std::str::FromStr>(text: &str) -> Vec<T>
where
    T::Err: std::fmt::Debug,
{
    text.split_whitespace()
        .map(|w| w.parse::<T>().expect("a number does not parse"))
        .collect()
}

fn array<const N: usize, T: std::str::FromStr + Copy>(text: &str) -> [T; N]
where
    T::Err: std::fmt::Debug,
{
    let v: Vec<T> = numbers(text);
    v.try_into()
        .unwrap_or_else(|_| panic!("expected {N} numbers in '{text}'"))
}

/// A parsed `DataArray` element and the section that holds it.
struct Parsed {
    section: String,
    name: String,
    components: usize,
    values: Values,
}

fn data_arrays(tokens: &[Token]) -> Vec<Parsed> {
    let mut section = String::new();
    let mut out = Vec::new();
    for token in tokens {
        let tag = token.tag.as_str();
        if let Some(name) = tag.strip_prefix('/') {
            if matches!(name, "Points" | "Polys" | "PointData" | "CellData") {
                section.clear();
            }
            continue;
        }
        let word = tag.split_whitespace().next().unwrap_or("");
        match word {
            "Points" | "Polys" | "PointData" | "CellData" => section = word.to_string(),
            "DataArray" => {
                assert_eq!(required(tag, "format"), "ascii");
                let values = match required(tag, "type").as_str() {
                    "Float64" => Values::Float(
                        token
                            .text
                            .split_whitespace()
                            .map(|w| w.parse::<f64>().expect("a float does not parse"))
                            .collect(),
                    ),
                    "Int64" => Values::Integer(numbers(&token.text)),
                    other => panic!("unexpected array type '{other}'"),
                };
                out.push(Parsed {
                    section: section.clone(),
                    name: required(tag, "Name"),
                    components: required(tag, "NumberOfComponents")
                        .parse()
                        .expect("components do not parse"),
                    values,
                });
            }
            _ => {}
        }
    }
    out
}

fn to_data(parsed: Parsed, association: Association) -> DataArray {
    DataArray {
        name: parsed.name,
        association,
        components: parsed.components,
        values: parsed.values,
        value_map: None,
    }
}

fn find_tag<'a>(tokens: &'a [Token], word: &str) -> &'a str {
    tokens
        .iter()
        .map(|t| t.tag.as_str())
        .find(|t| t.split_whitespace().next() == Some(word))
        .unwrap_or_else(|| panic!("no '{word}' tag"))
}

/// Read a `.vtp` text.
pub fn read_vtp(xml: &str) -> ReadPoly {
    let tokens = tokens(xml);
    let header = find_tag(&tokens, "VTKFile");
    assert_eq!(required(header, "type"), "PolyData");
    assert_eq!(required(header, "byte_order"), "LittleEndian");
    assert_eq!(required(header, "header_type"), "UInt64");
    let piece = find_tag(&tokens, "Piece");
    let point_count: usize = required(piece, "NumberOfPoints").parse().unwrap();
    let cell_count: usize = required(piece, "NumberOfPolys").parse().unwrap();
    for zero in ["NumberOfVerts", "NumberOfLines", "NumberOfStrips"] {
        assert_eq!(required(piece, zero), "0");
    }
    let normals_name = tokens
        .iter()
        .find(|t| t.tag.split_whitespace().next() == Some("PointData"))
        .and_then(|t| attribute(&t.tag, "Normals"));

    let mut vertices = Vec::new();
    let mut connectivity: Vec<i64> = Vec::new();
    let mut offsets: Vec<i64> = Vec::new();
    let mut arrays = Vec::new();
    for parsed in data_arrays(&tokens) {
        match (parsed.section.as_str(), parsed.name.as_str()) {
            ("Points", _) => {
                assert_eq!(parsed.components, 3);
                let Values::Float(f) = parsed.values else {
                    panic!("Points must be Float64")
                };
                vertices = f.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
            }
            ("Polys", "connectivity") => {
                let Values::Integer(v) = parsed.values else {
                    panic!("connectivity must be Int64")
                };
                connectivity = v;
            }
            ("Polys", "offsets") => {
                let Values::Integer(v) = parsed.values else {
                    panic!("offsets must be Int64")
                };
                offsets = v;
            }
            ("PointData", _) => arrays.push(to_data(parsed, Association::Vertex)),
            ("CellData", _) => arrays.push(to_data(parsed, Association::Cell)),
            (section, name) => panic!("unexpected array '{name}' in '{section}'"),
        }
    }
    assert_eq!(vertices.len(), point_count);
    assert_eq!(offsets.len(), cell_count);
    let mut triangles = Vec::new();
    let mut begin = 0usize;
    for &end in &offsets {
        let end = end as usize;
        assert_eq!(end - begin, 3, "a polygon is not a triangle");
        let c = &connectivity[begin..end];
        triangles.push([c[0] as u32, c[1] as u32, c[2] as u32]);
        begin = end;
    }
    assert_eq!(begin, connectivity.len());
    ReadPoly {
        vertices,
        triangles,
        cell_count,
        point_count,
        normals_name,
        arrays,
    }
}

/// Read a `.vti` text.
pub fn read_vti(xml: &str) -> ReadImage {
    let tokens = tokens(xml);
    let header = find_tag(&tokens, "VTKFile");
    assert_eq!(required(header, "type"), "ImageData");
    assert_eq!(required(header, "byte_order"), "LittleEndian");
    assert_eq!(required(header, "header_type"), "UInt64");
    let image = find_tag(&tokens, "ImageData");
    let piece = find_tag(&tokens, "Piece");
    let mut arrays = Vec::new();
    for parsed in data_arrays(&tokens) {
        assert_eq!(parsed.section, "CellData", "array '{}'", parsed.name);
        arrays.push(to_data(parsed, Association::Cell));
    }
    ReadImage {
        extent: array(&required(image, "WholeExtent")),
        piece_extent: array(&required(piece, "Extent")),
        origin: array(&required(image, "Origin")),
        spacing: array(&required(image, "Spacing")),
        arrays,
    }
}

/// Compare two value lists. A NaN equals a NaN.
pub fn same_values(a: &Values, b: &Values) -> bool {
    match (a, b) {
        (Values::Float(x), Values::Float(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|(p, q)| p == q || (p.is_nan() && q.is_nan()))
        }
        _ => a == b,
    }
}
