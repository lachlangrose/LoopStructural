//! Tests of the construction, the checks, the neighbours and the faces of `TetraSupport` (P1).

use loop_common_core::mesh::{MeshError, NO_NEIGHBOUR, Order, Orientation, TetraSupport};

const NB: u32 = NO_NEIGHBOUR;

// The 5 nodes of two tetrahedra that share the face (1, 2, 3).
fn two_nodes() -> Vec<[f64; 3]> {
    vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 1.0, 1.0],
    ]
}

// Two elements with positive volume.
fn two_elements() -> Vec<u32> {
    vec![0, 1, 2, 3, 1, 2, 3, 4]
}

// The correct neighbour table of the two elements.
fn two_neighbours() -> Vec<u32> {
    vec![1, NB, NB, NB, NB, NB, NB, 0]
}

fn build(
    nodes: Vec<[f64; 3]>,
    elements: Vec<u32>,
    neighbours: Option<Vec<u32>>,
    orientation: Orientation,
) -> Result<TetraSupport, MeshError> {
    TetraSupport::new(Order::P1, nodes, elements, neighbours, orientation, None)
}

fn two_mesh() -> TetraSupport {
    build(two_nodes(), two_elements(), None, Orientation::Positive).expect("valid mesh")
}

fn assert_send_sync<T: Send + Sync>() {}

fn close3(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() <= 1e-12)
}

#[test]
fn valid_mesh_has_expected_counts() {
    // The mesh keeps the sizes and the order that were given.
    let m = two_mesh();
    assert_eq!(m.order(), Order::P1);
    assert_eq!(m.width(), 4);
    assert_eq!(m.n_nodes(), 5);
    assert_eq!(m.n_elements(), 2);
    assert_eq!(m.element(1), &[1, 2, 3, 4]);
}

#[test]
fn shared_face_gives_neighbours() {
    // Each element has the other as neighbour on the face of the shared nodes.
    let m = two_mesh();
    assert_eq!(m.neighbours(0), [1, NB, NB, NB]);
    assert_eq!(m.neighbours(1), [NB, NB, NB, 0]);
}

#[test]
fn shared_face_gives_faces() {
    // One face: pair [1, 0], nodes ascending, normal is the cross product.
    let m = two_mesh();
    let f = m.faces();
    assert_eq!(f.pairs, vec![[1, 0]]);
    assert_eq!(f.nodes, vec![[1, 2, 3]]);
    assert_eq!(f.normals.len(), 1);
    assert!(close3(f.normals[0], [1.0, 1.0, 1.0]), "{:?}", f.normals[0]);
}

#[test]
fn negative_volume_is_rejected_when_positive_is_required() {
    // Swap two nodes of element 1 to make its volume negative.
    let elements = vec![0, 1, 2, 3, 2, 1, 3, 4];
    let r = build(two_nodes(), elements.clone(), None, Orientation::Positive);
    match r {
        Err(MeshError::InvertedElement { element, volume }) => {
            assert_eq!(element, 1);
            assert!(volume < 0.0);
        }
        other => panic!("expected InvertedElement, got {other:?}"),
    }
    assert!(build(two_nodes(), elements, None, Orientation::Any).is_ok());
}

#[test]
fn coplanar_nodes_give_empty_element() {
    let nodes = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    let r = build(nodes, vec![0, 1, 2, 3], None, Orientation::Any);
    assert_eq!(r.unwrap_err(), MeshError::EmptyElement { element: 0 });
}

#[test]
fn unused_node_is_rejected() {
    let mut nodes = two_nodes();
    nodes.push([5.0, 5.0, 5.0]);
    let r = build(nodes, two_elements(), None, Orientation::Positive);
    assert_eq!(r.unwrap_err(), MeshError::UnusedNode { node: 5 });
}

#[test]
fn node_index_out_of_range_is_rejected() {
    let r = build(two_nodes(), vec![0, 1, 2, 99], None, Orientation::Any);
    assert_eq!(
        r.unwrap_err(),
        MeshError::NodeIndexOutOfRange {
            element: 0,
            node: 99
        }
    );
}

#[test]
fn nan_coordinate_is_rejected() {
    let mut nodes = two_nodes();
    nodes[2][0] = f64::NAN;
    let r = build(nodes, two_elements(), None, Orientation::Any);
    assert_eq!(r.unwrap_err(), MeshError::NonFiniteNode { node: 2 });
}

#[test]
fn bad_element_length_is_rejected() {
    let r = build(two_nodes(), vec![0, 1, 2, 3, 4], None, Orientation::Any);
    assert_eq!(
        r.unwrap_err(),
        MeshError::BadElementLength { len: 5, width: 4 }
    );
}

#[test]
fn wrong_neighbour_entry_is_rejected() {
    // Change the entry of element 1, slot 3.
    let mut nb = two_neighbours();
    nb[7] = NB;
    let r = build(two_nodes(), two_elements(), Some(nb), Orientation::Positive);
    assert_eq!(
        r.unwrap_err(),
        MeshError::NeighboursMismatch {
            element: 1,
            slot: 3
        }
    );
}

#[test]
fn correct_neighbour_table_passes_and_equals_made_table() {
    let given = build(
        two_nodes(),
        two_elements(),
        Some(two_neighbours()),
        Orientation::Positive,
    )
    .expect("correct table");
    let made = two_mesh();
    for e in 0..2 {
        assert_eq!(given.neighbours(e), made.neighbours(e));
    }
    assert_eq!(given.digest(), made.digest());
}

#[test]
fn three_elements_on_one_face_are_rejected() {
    let mut nodes = two_nodes();
    nodes.push([1.0, 1.0, 1.5]);
    let elements = vec![0, 1, 2, 3, 1, 2, 3, 4, 1, 2, 3, 5];
    let r = build(nodes, elements, None, Orientation::Any);
    assert_eq!(
        r.unwrap_err(),
        MeshError::NonManifoldFace { face: [1, 2, 3] }
    );
}

#[test]
fn error_text_names_element_or_node() {
    // The text of each error has the number of the element or node.
    let cases: Vec<(MeshError, &str)> = vec![
        (
            MeshError::InvertedElement {
                element: 17,
                volume: -1.0,
            },
            "17",
        ),
        (MeshError::EmptyElement { element: 23 }, "23"),
        (MeshError::UnusedNode { node: 31 }, "31"),
        (
            MeshError::NodeIndexOutOfRange {
                element: 4,
                node: 99,
            },
            "99",
        ),
        (MeshError::NonFiniteNode { node: 41 }, "41"),
        (
            MeshError::NeighboursMismatch {
                element: 53,
                slot: 2,
            },
            "53",
        ),
    ];
    for (err, number) in cases {
        assert!(err.to_string().contains(number), "{err}");
    }
    let real = build(two_nodes(), vec![0, 1, 2, 99], None, Orientation::Any).unwrap_err();
    assert!(real.to_string().contains("99"));
}

#[test]
fn tetra_support_is_send_and_sync() {
    assert_send_sync::<TetraSupport>();
}

#[test]
fn digest_changes_with_one_coordinate() {
    let a = two_mesh();
    let mut nodes = two_nodes();
    nodes[4][2] = 1.25;
    let b = build(nodes, two_elements(), None, Orientation::Positive).expect("valid mesh");
    assert_ne!(a.digest(), b.digest());
}

#[test]
fn unit_tetrahedron_volume_and_barycentre() {
    let m = build(
        vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ],
        vec![0, 1, 2, 3],
        None,
        Orientation::Positive,
    )
    .expect("valid mesh");
    assert!((m.volume(0) - 1.0 / 6.0).abs() <= 1e-15);
    assert!(close3(m.barycentre(0), [0.25, 0.25, 0.25]));
}
