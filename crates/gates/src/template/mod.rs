//! A template as the detectors read it: its pieces ([`pieces`]), and where in
//! the HTML each value is printed ([`prints`]).

mod piece;
mod place;

pub use self::piece::Piece;
pub use self::piece::Shape;
pub use self::piece::pieces;
pub(crate) use self::piece::word;
pub use self::place::Place;
pub use self::place::Print;
pub use self::place::Quote;
pub use self::place::prints;
