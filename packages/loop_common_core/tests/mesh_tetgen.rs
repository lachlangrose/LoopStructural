//! Tests of the TetGen reader (FR-007, FR-008; story 2).

mod common;

use loop_common_core::mesh::{
    MeshError, Order, TetgenSource, TetraSupport, read_tetgen, read_tetgen_paths,
};
use std::fs;
use std::path::PathBuf;

const N_NODES: usize = 752;
const N_ELEMENTS: usize = 2582;

/// The three fixture texts.
struct Texts {
    node: String,
    ele: String,
    neigh: String,
}

fn texts() -> Texts {
    Texts {
        node: common::fixture_text("box.node"),
        ele: common::fixture_text("box.ele"),
        neigh: common::fixture_text("box.neigh"),
    }
}

/// Read three texts with the standard file names.
fn read(
    node: &str,
    ele: &str,
    neigh: Option<&str>,
    order: Order,
) -> Result<TetraSupport, MeshError> {
    read_tetgen(
        TetgenSource {
            name: "box.node",
            text: node,
        },
        TetgenSource {
            name: "box.ele",
            text: ele,
        },
        neigh.map(|text| TetgenSource {
            name: "box.neigh",
            text,
        }),
        order,
        None,
    )
}

/// Replace line `index` (from 0) of a text.
fn replace_line(text: &str, index: usize, new: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    lines[index] = new;
    lines.join("\n") + "\n"
}

/// Add `shift` to the first `n_cols` numbers of each data line (not the header), except -1.
fn shift_indices(text: &str, n_cols: usize, shift: i64) -> String {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if i == 0 || line.trim().is_empty() {
            out.push(line.to_string());
            continue;
        }
        let parts: Vec<String> = line
            .split_whitespace()
            .enumerate()
            .map(|(c, tok)| {
                if c < n_cols && tok != "-1" {
                    (tok.parse::<i64>().expect("integer") + shift).to_string()
                } else {
                    tok.to_string()
                }
            })
            .collect();
        out.push(parts.join(" "));
    }
    out.join("\n") + "\n"
}

/// Compare nodes, elements and neighbours of two meshes.
fn assert_same_mesh(a: &TetraSupport, b: &TetraSupport) {
    assert_eq!(a.n_nodes(), b.n_nodes());
    assert_eq!(a.n_elements(), b.n_elements());
    assert_eq!(a.nodes(), b.nodes());
    for e in 0..a.n_elements() {
        assert_eq!(a.element(e), b.element(e), "element {e}");
        assert_eq!(a.neighbours(e), b.neighbours(e), "neighbours {e}");
    }
}

#[test]
fn reads_fixture_with_neighbours() {
    let t = texts();
    let mesh = read(&t.node, &t.ele, Some(&t.neigh), Order::P1).expect("read");
    assert_eq!(mesh.n_nodes(), N_NODES);
    assert_eq!(mesh.n_elements(), N_ELEMENTS);
    assert_eq!(mesh.order(), Order::P1);
    assert_eq!(mesh.width(), 4);
}

#[test]
fn neighbours_are_optional() {
    let t = texts();
    let with = read(&t.node, &t.ele, Some(&t.neigh), Order::P1).expect("with");
    let without = read(&t.node, &t.ele, None, Order::P1).expect("without");
    for e in 0..N_ELEMENTS {
        assert_eq!(with.neighbours(e), without.neighbours(e), "element {e}");
    }
}

#[test]
fn changed_neighbour_number_is_rejected() {
    let t = texts();
    // Line index 1 is "0 734 2455 254 -1". Change 734 to 735.
    let bad = replace_line(&t.neigh, 1, "0 735 2455 254 -1");
    let err = read(&t.node, &t.ele, Some(&bad), Order::P1).expect_err("must fail");
    assert!(
        matches!(err, MeshError::NeighboursMismatch { .. }),
        "got {err:?}"
    );
}

#[test]
fn cut_element_file_gives_read_error_with_file_and_line() {
    let t = texts();
    let cut: String = t.ele.lines().take(100).collect::<Vec<_>>().join("\n") + "\n";
    let err = read(&t.node, &cut, None, Order::P1).expect_err("must fail");
    match &err {
        MeshError::Read { file, line, .. } => {
            assert_eq!(file, "box.ele");
            assert!(*line >= 1);
        }
        other => panic!("got {other:?}"),
    }
    let text = err.to_string();
    assert!(text.contains("box.ele"), "{text}");
    assert!(text.contains("line"), "{text}");
}

#[test]
fn header_count_too_large_gives_read_error() {
    let t = texts();
    let bad = replace_line(&t.ele, 0, "2583 4 0");
    let err = read(&t.node, &bad, None, Order::P1).expect_err("must fail");
    assert!(matches!(err, MeshError::Read { .. }), "got {err:?}");
}

#[test]
fn node_index_out_of_range_is_rejected() {
    let t = texts();
    let bad = replace_line(&t.ele, 1, "0 228 254 304 752");
    let err = read(&t.node, &bad, None, Order::P1).expect_err("must fail");
    assert!(
        matches!(err, MeshError::NodeIndexOutOfRange { node: 752, .. }),
        "got {err:?}"
    );
}

#[test]
fn unused_node_is_rejected() {
    let t = texts();
    let node = replace_line(&t.node, 0, "753 3 0 0") + "752 0.5 0.5 0.5\n";
    let err = read(&node, &t.ele, None, Order::P1).expect_err("must fail");
    assert!(
        matches!(err, MeshError::UnusedNode { node: 752 }),
        "got {err:?}"
    );
}

#[test]
fn one_based_files_give_the_same_mesh() {
    let t = texts();
    let zero = read(&t.node, &t.ele, Some(&t.neigh), Order::P1).expect("0-based");
    // .node: only the index column. .ele: index and 4 nodes. .neigh: index and 4 neighbours.
    let node1 = shift_indices(&t.node, 1, 1);
    let ele1 = shift_indices(&t.ele, 5, 1);
    let neigh1 = shift_indices(&t.neigh, 5, 1);
    let one = read(&node1, &ele1, Some(&neigh1), Order::P1).expect("1-based");
    assert_same_mesh(&zero, &one);
}

#[test]
fn comments_and_blank_lines_are_skipped_and_counted() {
    let t = texts();
    let plain = read(&t.node, &t.ele, Some(&t.neigh), Order::P1).expect("plain");

    let node = format!("# a comment\n\n{}", t.node);
    let ele = format!("\n# comment\n{}", t.ele);
    let neigh = format!("   \n{}", t.neigh);
    let noisy = read(&node, &ele, Some(&neigh), Order::P1).expect("noisy");
    assert_same_mesh(&plain, &noisy);

    // A text after "#" on a data line is ignored.
    let first = t.node.lines().nth(1).unwrap();
    let tail = replace_line(&t.node, 1, &format!("{first} # end of line"));
    let tailed = read(&tail, &t.ele, Some(&t.neigh), Order::P1).expect("tail comment");
    assert_same_mesh(&plain, &tailed);

    // Two skipped lines, then the header (line 3), then the first node (line 4).
    let bad = format!("# a\n\n{}", replace_line(&t.node, 1, "0 abc 0 0"));
    let err = read(&bad, &t.ele, None, Order::P1).expect_err("must fail");
    match err {
        MeshError::Read { file, line, .. } => {
            assert_eq!(file, "box.node");
            assert_eq!(line, 4);
        }
        other => panic!("got {other:?}"),
    }
}

#[test]
fn ten_node_elements_are_not_supported() {
    let t = texts();
    let bad = replace_line(&t.ele, 0, "2582 10 0");
    let err = read(&t.node, &bad, None, Order::P1).expect_err("must fail");
    assert!(
        matches!(err, MeshError::UnsupportedNodeCount { found: 10 }),
        "got {err:?}"
    );
}

#[test]
fn order_p2_adds_edge_nodes() {
    let t = texts();
    let mesh = read(&t.node, &t.ele, Some(&t.neigh), Order::P2).expect("p2");
    assert_eq!(mesh.order(), Order::P2);
    assert_eq!(mesh.width(), 10);
    assert!(mesh.n_nodes() > N_NODES);
    assert_eq!(mesh.n_elements(), N_ELEMENTS);
}

#[test]
fn inverted_element_is_rejected() {
    let node = "4 3 0 0\n0 0 0 0\n1 1 0 0\n2 0 1 0\n3 0 0 1\n";
    let good = "1 4 0\n0 0 1 2 3\n";
    let mesh = read(node, good, None, Order::P1).expect("good element");
    assert_eq!(mesh.n_elements(), 1);

    // Swap two nodes: the signed volume becomes negative.
    let bad = "1 4 0\n0 0 2 1 3\n";
    let err = read(node, bad, None, Order::P1).expect_err("must fail");
    assert!(
        matches!(err, MeshError::InvertedElement { element: 0, .. }),
        "got {err:?}"
    );
}

/// Make a unique folder in the temp directory.
fn unique_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("loop_tetgen_{tag}_{}_{nanos}", std::process::id()));
    fs::create_dir_all(&dir).expect("create dir");
    dir
}

#[test]
fn paths_read_and_missing_file() {
    let t = texts();
    let dir = unique_dir("paths");
    let node_path = dir.join("box.node");
    let ele_path = dir.join("box.ele");
    let neigh_path = dir.join("box.neigh");
    fs::write(&node_path, &t.node).expect("write node");
    fs::write(&ele_path, &t.ele).expect("write ele");
    fs::write(&neigh_path, &t.neigh).expect("write neigh");

    let from_text = read(&t.node, &t.ele, Some(&t.neigh), Order::P1).expect("text");
    let from_paths = read_tetgen_paths(&node_path, &ele_path, Some(&neigh_path), Order::P1, None);

    let missing = dir.join("missing.ele");
    let missing_result = read_tetgen_paths(&node_path, &missing, None, Order::P1, None);

    fs::remove_dir_all(&dir).expect("clean up");

    assert_same_mesh(&from_text, &from_paths.expect("paths"));
    match missing_result {
        Err(MeshError::Read { file, line, .. }) => {
            assert_eq!(line, 0);
            assert!(file.contains("missing.ele"), "{file}");
        }
        other => panic!("got {other:?}"),
    }
}

#[test]
fn bad_coordinates_give_read_error() {
    let t = texts();
    for bad_value in ["NaN", "abc", "inf"] {
        let node = replace_line(&t.node, 1, &format!("0 {bad_value} 0 0"));
        let err = read(&node, &t.ele, None, Order::P1).expect_err("must fail");
        assert!(
            matches!(err, MeshError::Read { .. }),
            "{bad_value}: got {err:?}"
        );
    }
}

#[test]
fn p2_tetgen_uses_sorted_numbering() {
    let (node, ele) = (
        common::fixture_text("box.node"),
        common::fixture_text("box.ele"),
    );
    let src = |name, text| TetgenSource { name, text };
    let p1 = read_tetgen(src("n", &node), src("e", &ele), None, Order::P1, None).unwrap();
    let p2 = read_tetgen(src("n", &node), src("e", &ele), None, Order::P2, None).unwrap();
    let edges = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    let slot = [6, 9, 5, 7, 8, 4];
    let mut keys: Vec<(u32, u32)> = (0..p1.n_elements())
        .flat_map(|e| {
            let c = p1.element(e).to_vec();
            edges.map(|(i, j)| (c[i].min(c[j]), c[i].max(c[j])))
        })
        .collect();
    keys.sort_unstable();
    keys.dedup();
    let n1 = p1.n_nodes() as u32;
    for e in 0..p2.n_elements() {
        let r = p2.element(e);
        assert_eq!(&r[..4], p1.element(e));
        for (k, &(i, j)) in edges.iter().enumerate() {
            let rank = keys
                .binary_search(&(r[i].min(r[j]), r[i].max(r[j])))
                .unwrap() as u32;
            assert_eq!(r[slot[k]], n1 + rank, "element {e} edge {k}");
        }
    }
}

#[test]
fn index_overflow_in_node_file_gives_read_error() {
    let node = "2 3 0 0\n9223372036854775807 0 0 0\n0 1 0 0\n";
    let ele = "1 4 0\n0 0 0 0 0\n";
    let err = read(node, ele, None, Order::P1).expect_err("must fail");
    assert!(matches!(err, MeshError::Read { .. }), "got {err:?}");
}

#[test]
fn index_overflow_with_smallest_base_gives_read_error() {
    let node = "1 3 0 0\n-9223372036854775808 0 0 0\n";
    let ele = "1 4 0\n0 0 0 0 0\n";
    let err = read(node, ele, None, Order::P1).expect_err("must fail");
    assert!(matches!(err, MeshError::Read { .. }), "got {err:?}");
}
