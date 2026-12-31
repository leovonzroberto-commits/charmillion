//! The drawing side of the shell. Containers live in the system compositor, which animates
//! them on its own; what is inside them is painted with Direct2D only when it changes.
pub mod effect;
pub mod gfx;
pub mod fx;
pub mod glass;
pub mod painter;
pub mod parts;
pub mod play;
mod shape;
pub mod thumbs;

pub use gfx::{Gfx, Layer};
pub use glass::{Backdrop, Glass, GlassStyle, Shape};
pub use painter::{Align, Bitmap, Pen, Painter, TextStyle};
pub use thumbs::Thumbs;
