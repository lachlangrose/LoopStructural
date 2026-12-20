//! Write the surfaces and the block model of a recipe as VTK XML files.
//! Use: export_surfaces RECIPE OUT_DIR
//! The RECIPE argument is a version 3 recipe. `convert_recipe` converts a version 2 recipe.
//! The program writes `<name>.vtp` for each stratigraphic and fault surface and
//! `block_model.vti` for the block model. It prints each warning of the writer.
//! The file `OUT_DIR/expected.npz` holds the same arrays, for a second reader:
//! `v{i}`, `t{i}`, `n{i}` (vertices, triangles, normals of surface i), `name{i}` (the file
//! name without the suffix, as UTF-8 bytes), `unit_id`, `origin`, `cell_sizes` and `cells`.
//! Exit code: 0 done, 2 usage, load, build or write error.
use loop_io_core::{
    Association, ModelObject, NORMALS, Surface, UNIT_ID, Values, vtk::write_object,
};
use loop_model_core::api::{LoadOptions, Model};
use loop_model_core::surfaces::BlockModelRequest;
use npyz::WriterBuilder;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

fn fail(message: String) -> ! {
    eprintln!("error: {message}");
    std::process::exit(2)
}

/// A file name from a surface name: a letter, a digit, `-` and `_` stay, all else becomes `_`.
fn file_stem(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Write one array of the archive. `shape` is the shape of the array.
fn put<T: npyz::AutoSerialize>(
    zip: &mut zip::ZipWriter<std::fs::File>,
    name: &str,
    shape: &[u64],
    values: impl IntoIterator<Item = T>,
) -> Result<(), String> {
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file(format!("{name}.npy"), options)
        .map_err(|e| e.to_string())?;
    let mut array = npyz::WriteOptions::new()
        .default_dtype()
        .shape(shape)
        .writer(&mut *zip)
        .begin_nd()
        .map_err(|e| e.to_string())?;
    array.extend(values).map_err(|e| e.to_string())?;
    array.finish().map_err(|e| e.to_string())
}

/// Write the file of one object and print its warning.
fn write(object: ModelObject, stem: &str, out: &Path) -> Result<(), String> {
    let (path, warning) =
        write_object(&object, &out.join(stem)).map_err(|e| format!("{stem}: {e}"))?;
    if let Some(warning) = warning {
        println!("warning: {warning}");
    }
    println!("wrote {}", path.display());
    Ok(())
}

/// The vertex normals of a surface, 3 values for each vertex.
fn normals(surface: &Surface) -> Result<&[f64], String> {
    surface
        .data
        .iter()
        .find(|a| a.name == NORMALS && a.association == Association::Vertex)
        .and_then(|a| match &a.values {
            Values::Float(v) => Some(v.as_slice()),
            _ => None,
        })
        .ok_or_else(|| format!("{}: the surface has no normals", surface.name))
}

fn run(recipe: &str, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("cannot make {}: {e}", out.display()))?;
    let factory = Arc::new(loop_interpolation_core::StandardFactory);
    let opts = LoadOptions {
        solved_fields: false,
        ..LoadOptions::default()
    };
    let mut model = Model::from_recipe_file(Path::new(recipe), factory, opts)
        .map_err(|e| format!("cannot load {recipe}: {e}"))?;
    model
        .update()
        .map_err(|e| format!("cannot build {recipe}: {e}"))?;
    let mut surfaces = model
        .stratigraphic_surfaces(None, false, None)
        .map_err(|e| e.to_string())?
        .surfaces;
    surfaces.extend(
        model
            .fault_surfaces(None, None)
            .map_err(|e| e.to_string())?
            .surfaces,
    );
    let block = model
        .block_model(&BlockModelRequest::default())
        .map_err(|e| e.to_string())?
        .block_model;

    let file = std::fs::File::create(out.join("expected.npz")).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    // The stems in use. "block_model" is the stem of the block model file.
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    used.insert("block_model".to_string());
    for (i, surface) in surfaces.iter().enumerate() {
        let mut stem = file_stem(&surface.name);
        if !used.insert(stem.clone()) {
            // A stem that is already used gets the surface index. The file name and the
            // name key of expected.npz use the same stem.
            let base = stem.clone();
            let mut extra = i;
            stem = format!("{base}_{extra}");
            while !used.insert(stem.clone()) {
                extra += surfaces.len();
                stem = format!("{base}_{extra}");
            }
        }
        let flat = surface.vertices.iter().flatten().copied();
        put(
            &mut zip,
            &format!("v{i}"),
            &[surface.vertices.len() as u64, 3],
            flat,
        )?;
        let tri = surface.triangles.iter().flatten().copied();
        put(
            &mut zip,
            &format!("t{i}"),
            &[surface.triangles.len() as u64, 3],
            tri,
        )?;
        let n = normals(surface)?;
        put(
            &mut zip,
            &format!("n{i}"),
            &[surface.vertices.len() as u64, 3],
            n.iter().copied(),
        )?;
        let bytes = stem.as_bytes();
        put(
            &mut zip,
            &format!("name{i}"),
            &[bytes.len() as u64],
            bytes.iter().copied(),
        )?;
        let mut named = surface.clone();
        named.name = stem.clone();
        write(ModelObject::Surface(named), &stem, out)?;
    }
    let ids = block
        .data
        .iter()
        .find(|a| a.name == UNIT_ID)
        .and_then(|a| match &a.values {
            Values::Integer(v) => Some(v.clone()),
            _ => None,
        })
        .ok_or("the block model has no unit ids")?;
    put(&mut zip, "unit_id", &[ids.len() as u64], ids)?;
    put(&mut zip, "origin", &[3], block.origin)?;
    put(&mut zip, "cell_sizes", &[3], block.cell_sizes)?;
    put(&mut zip, "cells", &[3], block.cells)?;
    zip.finish().map_err(|e| e.to_string())?;
    write(ModelObject::BlockModel(block), "block_model", out)?;
    std::io::stdout().flush().map_err(|e| e.to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        fail("use: export_surfaces RECIPE OUT_DIR".to_string());
    }
    if let Err(message) = run(&args[1], Path::new(&args[2])) {
        fail(message);
    }
}
