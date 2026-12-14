//! The detectors the gate runs on an app's tree.
//!
//! Each detector reads the tree and names what the recipes did not make or no
//! longer match: hand-built code where a recipe exists, markup outside the
//! React frontend, a folder the scaffolding does not know. It reports; it
//! never writes. The crate holds none yet.
//!
//! It may read `ignibyte-recipes`; the recipes never read it.

// TICKET-005 brings the walk, the markup and scaffold detectors.
