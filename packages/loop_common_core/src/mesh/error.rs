//! Errors of the tetrahedral mesh.

use std::fmt;

/// An error from the construction or the reading of a mesh.
#[derive(Debug, Clone, PartialEq)]
pub enum MeshError {
    /// A TetGen file is cut short, has a bad count or a bad number. `line` counts from 1.
    Read {
        /// The name of the file or source.
        file: String,
        /// The line number, from 1. 0 when the file cannot be read.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// A node has a coordinate that is not finite.
    NonFiniteNode {
        /// The node index.
        node: usize,
    },
    /// The element list length is not a multiple of the element width.
    BadElementLength {
        /// The length of the element list.
        len: usize,
        /// The number of nodes of one element.
        width: usize,
    },
    /// An element names a node that does not exist.
    NodeIndexOutOfRange {
        /// The element index.
        element: usize,
        /// The bad node index.
        node: u32,
    },
    /// An element has a volume of zero, or not finite.
    EmptyElement {
        /// The element index.
        element: usize,
    },
    /// An element has a volume of zero or less, and the orientation must be positive.
    InvertedElement {
        /// The element index.
        element: usize,
        /// The signed volume.
        volume: f64,
    },
    /// A node is not used by any element.
    UnusedNode {
        /// The node index.
        node: usize,
    },
    /// The given neighbour table differs from the elements.
    NeighboursMismatch {
        /// The element index.
        element: usize,
        /// The slot (0 to 3) in the element row.
        slot: usize,
    },
    /// Three or more elements share one face.
    NonManifoldFace {
        /// The 3 corner nodes of the face.
        face: [u32; 3],
    },
    /// The element has a node count that this reader does not support.
    UnsupportedNodeCount {
        /// The node count found.
        found: usize,
    },
    /// The grid for a split mesh is not valid.
    BadGrid {
        /// What is wrong.
        reason: String,
    },
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MeshError::Read {
                file,
                line,
                message,
            } => {
                if *line == 0 {
                    write!(f, "{file}: {message}")
                } else {
                    write!(f, "{file}, line {line}: {message}")
                }
            }
            MeshError::NonFiniteNode { node } => {
                write!(f, "node {node} has a coordinate that is not finite")
            }
            MeshError::BadElementLength { len, width } => {
                write!(
                    f,
                    "element list has {len} values, not a multiple of {width}"
                )
            }
            MeshError::NodeIndexOutOfRange { element, node } => {
                write!(
                    f,
                    "element {element} uses node {node}, which does not exist"
                )
            }
            MeshError::EmptyElement { element } => {
                write!(f, "element {element} has volume 0")
            }
            MeshError::InvertedElement { element, volume } => {
                write!(f, "element {element} has volume {volume}, 0 or less")
            }
            MeshError::UnusedNode { node } => {
                write!(f, "node {node} is not used by any element")
            }
            MeshError::NeighboursMismatch { element, slot } => {
                write!(
                    f,
                    "neighbour table differs from the elements at element {element}, slot {slot}"
                )
            }
            MeshError::NonManifoldFace { face } => {
                write!(
                    f,
                    "face {} {} {} is shared by 3 or more elements",
                    face[0], face[1], face[2]
                )
            }
            MeshError::UnsupportedNodeCount { found } => {
                write!(f, "elements with {found} nodes are not supported")
            }
            MeshError::BadGrid { reason } => write!(f, "bad grid: {reason}"),
        }
    }
}

impl std::error::Error for MeshError {}
