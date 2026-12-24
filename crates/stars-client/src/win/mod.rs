//! Windows, as Windows 3.11 has them.

pub mod desk;
pub mod form;
pub mod look;
pub mod memo;
pub mod menu;
pub mod message;
pub mod plan;
pub mod popup;
pub mod scroll;
pub mod slant;
pub mod text;

pub use desk::{Answer, Busy, Desk, Frame, Reply, Window};
pub use form::{Act, Form, What};
