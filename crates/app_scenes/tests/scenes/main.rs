//! The link against a real 3D program. Set `SCENE_LIBRARY` to a Python that has it as a library (docs/decisions/0015-scenes.md says how).
//! Without one these tests say so and pass, as they do on a computer where nobody has it.

#![cfg(test)]

mod bench;
mod faults;
mod making;
mod open;
mod stand_in;
mod used;
