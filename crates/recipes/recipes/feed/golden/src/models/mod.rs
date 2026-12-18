mod user;

pub use user::{User, UserFactory};

// @generated:begin ignibyte models
mod incident;
mod notice;
mod vehicle;

pub use incident::Incident;
pub use notice::Notice;
pub use vehicle::{Vehicle, VehicleStatus};
// @generated:end
