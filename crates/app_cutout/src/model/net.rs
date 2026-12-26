//! One model file, ready to be asked. The only place that knows the runtime.

use crate::fault::CutoutFault;
use ort::environment::Environment;
use ort::ep::DirectML;
use ort::ep::directml::PerformancePreference;
use ort::session::builder::SessionBuilder;
use ort::session::{Session, SessionInputValue};
use ort::value::TensorRef;
use std::path::Path;

/// Numbers in a box of any number of sides, the last side closest together.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Block {
    pub shape: Vec<usize>,
    pub data: Vec<f32>,
}

impl Block {
    pub fn new(shape: impl Into<Vec<usize>>, data: Vec<f32>) -> Self {
        let shape = shape.into();
        debug_assert_eq!(shape.iter().product::<usize>(), data.len());
        Self { shape, data }
    }

    pub fn zeros(shape: impl Into<Vec<usize>>) -> Self {
        let shape = shape.into();
        let count = shape.iter().product();
        Self { shape, data: vec![0.0; count] }
    }

    /// `[1, channels, places]` or `[1, channels, h, w]` as `[places, 1, channels]`.
    pub fn places_first(&self) -> Self {
        let channels = self.shape.get(1).copied().unwrap_or(1).max(1);
        let places = self.data.len() / channels;
        let mut data = vec![0.0; self.data.len()];
        for (channel, row) in self.data.chunks_exact(places.max(1)).enumerate() {
            data.iter_mut().skip(channel).step_by(channels).zip(row).for_each(|(to, from)| *to = *from);
        }
        Self::new([places, 1, channels], data)
    }
}

/// The library that runs the models, opened once for the whole program.
pub(crate) struct Runtime {
    environment: Environment,
    on_card: bool,
}

impl Runtime {
    /// `folder` holds the library. On Windows it runs on the graphics card, elsewhere (the tests) on the processor.
    pub fn open(folder: &Path) -> Result<Self, CutoutFault> {
        let fault = |why: String| CutoutFault::Runtime(why);
        let library = if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" };
        if cfg!(windows) {
            // Windows has an older one of its own, which would be found first.
            ort::util::preload_dylib(folder.join("DirectML.dll")).map_err(|e| fault(e.to_string()))?;
        }
        let builder = ort::init_from(folder.join(library)).map_err(|e| fault(e.to_string()))?;
        let environment = builder.with_telemetry(false).build().map_err(|e| fault(e.to_string()))?;
        Ok(Self { environment, on_card: cfg!(windows) })
    }

    pub fn load(&self, file: &Path) -> Result<Net, CutoutFault> {
        self.session(file).map(|session| Net { session }).map_err(|e| fault_of(&e))
    }

    /// The same for a file that DirectML refuses as it is: see [`mend`].
    pub fn load_mended(&self, file: &Path) -> Result<Net, CutoutFault> {
        let mut bytes = std::fs::read(file).map_err(|e| CutoutFault::disk(file, &e))?;
        mend(&mut bytes);
        let session = self.builder().and_then(|mut builder| builder.commit_from_memory(&bytes));
        session.map(|session| Net { session }).map_err(|e| fault_of(&e))
    }

    fn session(&self, file: &Path) -> ort::Result<Session> {
        self.builder()?.commit_from_file(file)
    }

    fn builder(&self) -> ort::Result<SessionBuilder> {
        let mut builder = Session::builder(&self.environment)?;
        if self.on_card {
            // His laptop has two cards. The fast one is wanted.
            let card = DirectML::default().with_performance_preference(PerformancePreference::HighPerformance);
            builder = builder.with_execution_providers([card.build().error_on_failure()])?;
            // DirectML asks for both of these.
            builder = builder.with_memory_pattern(false)?.with_parallel_execution(false)?;
        }
        Ok(builder)
    }
}

/// A step that gives a block another shape can say "whatever is left" for one side, and also that a side of nothing is
/// meant as nothing. DirectML takes a shape with both for a wrong one, and then nothing of the model runs. No shape here
/// has a side of nothing, so the second is taken away, which changes no answer.
fn mend(model: &mut [u8]) {
    /// How the file writes it: a name of nine letters, and then a whole number, 1.
    const SAID: &[u8] = b"\x0a\x09allowzero\x18\x01";
    let mut from = 0;
    while let Some(at) = model.get(from..).and_then(|rest| rest.windows(SAID.len()).position(|part| part == SAID)) {
        from += at + SAID.len();
        if let Some(last) = model.get_mut(from - 1) {
            *last = 0;
        }
    }
}

fn fault_of(why: &ort::Error) -> CutoutFault {
    let text = why.to_string();
    // What DirectX says when the memory of the card is used up.
    if text.contains("887A0005") || text.contains("8007000E") {
        CutoutFault::Memory
    } else {
        CutoutFault::Runtime(text)
    }
}

/// What a model is given.
pub(crate) enum Given<'a> {
    Block(&'a Block),
    /// Whole numbers.
    Labels(&'a [usize], &'a [i32]),
}

impl<'a> From<&'a Block> for Given<'a> {
    fn from(block: &'a Block) -> Self {
        Self::Block(block)
    }
}

pub(crate) struct Net {
    session: Session,
}

impl Net {
    /// The answers in the order they are asked for.
    pub fn run<const N: usize>(
        &mut self,
        given: &[(&str, Given<'_>)],
        wanted: [&str; N],
    ) -> Result<[Block; N], CutoutFault> {
        self.ask(given, wanted).map_err(|e| fault_of(&e))
    }

    fn ask<const N: usize>(&mut self, given: &[(&str, Given<'_>)], wanted: [&str; N]) -> ort::Result<[Block; N]> {
        let mut inputs: Vec<(&str, SessionInputValue<'_>)> = Vec::with_capacity(given.len());
        for (name, value) in given {
            let value = match value {
                Given::Block(block) => TensorRef::from_array_view((block.shape.clone(), block.data.as_slice()))?.into(),
                Given::Labels(shape, labels) => TensorRef::from_array_view((shape.to_vec(), *labels))?.into(),
            };
            inputs.push((name, value));
        }
        let outputs = self.session.run(inputs)?;
        let mut out = std::array::from_fn(|_| Block::default());
        for (slot, name) in out.iter_mut().zip(wanted) {
            let value = outputs.get(name).ok_or_else(|| ort::Error::new(format!("the model has no answer {name}")))?;
            let (shape, data) = value.try_extract_tensor::<f32>()?;
            *slot = Block::new(shape.iter().map(|n| *n as usize).collect::<Vec<_>>(), data.to_vec());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_may_say_whatever_is_left_and_nothing_else_is_touched() {
        let mut model =
            b"\x01\x0a\x09allowzero\x18\x01\xa0\x01\x02 allowzero\x18\x01 \x0a\x09allowzero\x18\x01".to_vec();
        mend(&mut model);
        assert_eq!(model, b"\x01\x0a\x09allowzero\x18\x00\xa0\x01\x02 allowzero\x18\x01 \x0a\x09allowzero\x18\x00");
    }

    #[test]
    fn places_come_first_when_a_picture_is_read_as_a_list() {
        let block = Block::new([1, 2, 1, 3], vec![1.0, 2.0, 3.0, 10.0, 20.0, 30.0]);
        assert_eq!(block.places_first(), Block::new([3, 1, 2], vec![1.0, 10.0, 2.0, 20.0, 3.0, 30.0]));
    }
}
