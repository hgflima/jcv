//! JSON Canvas 1.0 model and parser.
//!
//! Spec: <https://jsoncanvas.org/spec/1.0/>

pub mod model;
pub mod parse;
pub mod spec_version;

pub use model::{Canvas, Edge, EdgeEnd, FileNode, GroupNode, LinkNode, Node, Side, TextNode};
pub use spec_version::SPEC_VERSION;
