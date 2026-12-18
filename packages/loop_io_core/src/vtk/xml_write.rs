//! Writer for the VTK XML file formats (`.vtp` and `.vti`).

use std::fmt;
use std::fmt::Write as _;

use crate::object::{
    Association, BlockModel, COLOUR, DataArray, ModelObject, NORMALS, Surface, Values,
};

/// What a write left out.
///
/// One warning is made for each write that left something out.
///
/// Attributes
/// ----------
/// object : String
///     The name of the object.
/// left_out : Vec<String>
///     The names of the parts that the file does not hold.
#[derive(Clone, Debug, PartialEq)]
pub struct WriteWarning {
    pub object: String,
    pub left_out: Vec<String>,
}

impl fmt::Display for WriteWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: the VTK XML file does not hold {}; they are left out",
            self.object,
            self.left_out.join(", ")
        )
    }
}

/// The error of a write.
///
/// Attributes
/// ----------
/// 0 : String
///     The text of the error.
#[derive(Debug)]
pub struct WriteError(pub String);

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WriteError {}

impl From<std::io::Error> for WriteError {
    fn from(error: std::io::Error) -> Self {
        WriteError(error.to_string())
    }
}

const HEADER_POLY: &str = "<?xml version=\"1.0\"?>\n<VTKFile type=\"PolyData\" version=\"1.0\" byte_order=\"LittleEndian\" header_type=\"UInt64\">\n";

/// The text of one `f64`: the shortest text that reads back the same value.
fn float_text(value: f64) -> String {
    if value.is_nan() {
        "nan".to_string()
    } else {
        format!("{value:?}")
    }
}

/// The text of `name` for an XML attribute value.
fn escape(name: &str) -> String {
    let mut text = String::with_capacity(name.len());
    for character in name.chars() {
        match character {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' => text.push_str("&gt;"),
            '"' => text.push_str("&quot;"),
            '\'' => text.push_str("&apos;"),
            _ => text.push(character),
        }
    }
    text
}

fn triple(v: [f64; 3]) -> String {
    format!(
        "{} {} {}",
        float_text(v[0]),
        float_text(v[1]),
        float_text(v[2])
    )
}

/// True if the file holds the array: a number array of a vertex or a cell.
fn writable(array: &DataArray) -> bool {
    array.association != Association::Object && !matches!(array.values, Values::Text(_))
}

/// Add one ASCII `DataArray` element.
fn push_array(
    text: &mut String,
    indent: usize,
    kind: &str,
    name: &str,
    components: usize,
    values: impl Iterator<Item = String>,
) {
    let pad = " ".repeat(indent);
    let _ = write!(
        text,
        "{pad}<DataArray type=\"{kind}\" Name=\"{}\" NumberOfComponents=\"{components}\" format=\"ascii\">",
        escape(name)
    );
    for (i, v) in values.enumerate() {
        if i > 0 {
            text.push(' ');
        }
        text.push_str(&v);
    }
    text.push_str("</DataArray>\n");
}

fn push_data(text: &mut String, array: &DataArray) {
    match &array.values {
        Values::Float(v) => push_array(
            text,
            8,
            "Float64",
            &array.name,
            array.components,
            v.iter().map(|&x| float_text(x)),
        ),
        Values::Integer(v) => push_array(
            text,
            8,
            "Int64",
            &array.name,
            array.components,
            v.iter().map(|x| x.to_string()),
        ),
        Values::Text(_) => {}
    }
}

/// The one warning of a write: the parts that the file does not hold.
fn warning(object: &str, data: &[DataArray], has_frame: bool) -> WriteWarning {
    let mut left_out = Vec::new();
    if data.iter().any(|a| a.value_map.is_some()) {
        left_out.push("value map".to_string());
    }
    if data
        .iter()
        .any(|a| a.name == COLOUR && a.association == Association::Object)
    {
        left_out.push("colour".to_string());
    }
    for a in data {
        if a.association == Association::Object && a.name != COLOUR {
            left_out.push(a.name.clone());
        }
    }
    if data
        .iter()
        .any(|a| a.association != Association::Object && matches!(a.values, Values::Text(_)))
    {
        left_out.push("text arrays".to_string());
    }
    left_out.push("object name".to_string());
    if has_frame {
        left_out.push("frame".to_string());
    }
    WriteWarning {
        object: object.to_string(),
        left_out,
    }
}

/// Write a surface as an ASCII `.vtp` file (PolyData).
///
/// Parameters
/// ----------
/// surface : &Surface
///     The surface to write.
/// out : &mut dyn Write
///     The destination of the bytes.
///
/// Returns
/// -------
/// Result<Option<WriteWarning>, WriteError>
///     A warning if the file leaves something out.
pub fn write_vtp(
    surface: &Surface,
    out: &mut dyn std::io::Write,
) -> Result<Option<WriteWarning>, WriteError> {
    surface.check().map_err(|e| WriteError(e.to_string()))?;
    let n = surface.vertices.len();
    let m = surface.triangles.len();
    let mut text = String::new();
    text.push_str(HEADER_POLY);
    text.push_str("  <PolyData>\n");
    let _ = writeln!(
        text,
        "    <Piece NumberOfPoints=\"{n}\" NumberOfVerts=\"0\" NumberOfLines=\"0\" NumberOfStrips=\"0\" NumberOfPolys=\"{m}\">"
    );
    text.push_str("      <Points>\n");
    let flat: Vec<f64> = surface.vertices.iter().flatten().copied().collect();
    push_array(
        &mut text,
        8,
        "Float64",
        "Points",
        3,
        flat.iter().map(|&v| float_text(v)),
    );
    text.push_str("      </Points>\n      <Polys>\n");
    push_array(
        &mut text,
        8,
        "Int64",
        "connectivity",
        1,
        surface.triangles.iter().flatten().map(|v| v.to_string()),
    );
    push_array(
        &mut text,
        8,
        "Int64",
        "offsets",
        1,
        (1..=m).map(|i| (3 * i).to_string()),
    );
    text.push_str("      </Polys>\n");
    let written = |a: &&DataArray| writable(a);
    let has_normals = surface.data.iter().any(|a| {
        a.name == NORMALS
            && a.association == Association::Vertex
            && a.components == 3
            && writable(a)
    });
    for (association, section) in [
        (Association::Vertex, "PointData"),
        (Association::Cell, "CellData"),
    ] {
        let arrays: Vec<&DataArray> = surface
            .data
            .iter()
            .filter(|a| a.association == association)
            .filter(written)
            .collect();
        if arrays.is_empty() {
            continue;
        }
        if section == "PointData" && has_normals {
            let _ = writeln!(text, "      <PointData Normals=\"{NORMALS}\">");
        } else {
            let _ = writeln!(text, "      <{section}>");
        }
        for a in arrays {
            push_data(&mut text, a);
        }
        let _ = writeln!(text, "      </{section}>");
    }
    text.push_str("    </Piece>\n  </PolyData>\n</VTKFile>\n");
    let warning = warning(&surface.name, &surface.data, false);
    out.write_all(text.as_bytes())?;
    Ok(Some(warning))
}

/// Write a block model as an ASCII `.vti` file (ImageData).
///
/// Parameters
/// ----------
/// block : &BlockModel
///     The block model to write.
/// out : &mut dyn Write
///     The destination of the bytes.
///
/// Returns
/// -------
/// Result<Option<WriteWarning>, WriteError>
///     A warning if the file leaves something out.
pub fn write_vti(
    block: &BlockModel,
    out: &mut dyn std::io::Write,
) -> Result<Option<WriteWarning>, WriteError> {
    block.check().map_err(|e| WriteError(e.to_string()))?;
    let [nx, ny, nz] = block.cells;
    let extent = format!("0 {nx} 0 {ny} 0 {nz}");
    let mut text = String::new();
    text.push_str(&HEADER_POLY.replace("PolyData", "ImageData"));
    let _ = writeln!(
        text,
        "  <ImageData WholeExtent=\"{extent}\" Origin=\"{}\" Spacing=\"{}\">",
        triple(block.origin),
        triple(block.cell_sizes)
    );
    let _ = writeln!(text, "    <Piece Extent=\"{extent}\">");
    let arrays: Vec<&DataArray> = block
        .data
        .iter()
        .filter(|a| a.association == Association::Cell && writable(a))
        .collect();
    if !arrays.is_empty() {
        text.push_str("      <CellData>\n");
        for a in arrays {
            push_data(&mut text, a);
        }
        text.push_str("      </CellData>\n");
    }
    text.push_str("    </Piece>\n  </ImageData>\n</VTKFile>\n");
    let warning = warning(&block.name, &block.data, block.frame.is_some());
    out.write_all(text.as_bytes())?;
    Ok(Some(warning))
}

/// Write the object to `path`.
///
/// The suffix is `.vtp` or `.vti`. The suffix is added if the path has another one.
///
/// Parameters
/// ----------
/// object : &ModelObject
///     The object to write.
/// path : &Path
///     The path of the file.
///
/// Returns
/// -------
/// Result<(PathBuf, Option<WriteWarning>), WriteError>
///     The path that was written and a warning if the file leaves something out.
pub fn write_object(
    object: &ModelObject,
    path: &std::path::Path,
) -> Result<(std::path::PathBuf, Option<WriteWarning>), WriteError> {
    let (name, extension) = match object {
        ModelObject::Surface(_) => ("surface", "vtp"),
        ModelObject::BlockModel(_) => ("block model", "vti"),
    };
    let path = if path.extension().and_then(|e| e.to_str()) == Some(extension) {
        path.to_path_buf()
    } else {
        // Add the suffix to the full file name: `with_extension` would replace a dotted part.
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{extension}"));
        path.with_file_name(name)
    };
    // Write into memory first: a failed write must not leave a file.
    let mut bytes = Vec::new();
    let warning = match object {
        ModelObject::Surface(s) => write_vtp(s, &mut bytes)?,
        ModelObject::BlockModel(b) => write_vti(b, &mut bytes)?,
    };
    std::fs::write(&path, bytes).map_err(|e| {
        WriteError(format!(
            "the {name} does not write to {}: {e}",
            path.display()
        ))
    })?;
    Ok((path, warning))
}
