//! hobel-light's rendering tests on a real device, in one binary so a change to `hobel` relinks one
//! test executable for them instead of four. `builtin_shaders` stays its own target: the Metal
//! shader capture runs it alone by name.

mod continuous_corners;
mod glass;
mod targets;
mod unlit;
