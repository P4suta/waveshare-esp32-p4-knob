use crate::{
    ports::{CaptureFault, CaptureIo},
    state::System,
};
use device_core::diagnostics::CodecPath;
use embassy_futures::yield_now;

/// How many steps of the input codec the task walks before it lets the other tasks run.
const STEPS_PER_TURN: usize = 8;

/// Walks the steps of one sequence of the input codec, and lets the other tasks run after each few of them.
///
/// An update reads its register and writes the read value with the bits of its mask replaced.
/// A keep reads its register, and a restore writes the value of the last keep, which comes back from the walk.
async fn walk(
    codec: &mut impl CaptureIo,
    steps: &[es7210::Step],
    kept: Option<u8>,
) -> Result<Option<u8>, CaptureFault> {
    let mut kept = kept;
    for (index, step) in steps.iter().enumerate() {
        match *step {
            es7210::Step::Write { register, value } => codec.write(register, value)?,
            es7210::Step::Update {
                register,
                mask,
                value,
            } => {
                let read = codec.read(register)?;
                codec.write(register, es7210::updated(read, mask, value))?;
            }
            es7210::Step::Keep { register } => kept = Some(codec.read(register)?),
            es7210::Step::Restore { register } => {
                codec.write(register, kept.ok_or(CaptureFault)?)?;
            }
        }
        if (index + 1) % STEPS_PER_TURN == 0 {
            yield_now().await;
        }
    }
    Ok(kept)
}

/// Opens the input codec, selects the format of the stream, and starts the input path, and gives the kept clock gates.
async fn open(codec: &mut impl CaptureIo) -> Result<u8, CaptureFault> {
    let kept = walk(codec, &es7210::OPEN, None)
        .await?
        .ok_or(CaptureFault)?;
    walk(codec, &es7210::FORMAT, Some(kept)).await?;
    walk(codec, &es7210::START, Some(kept)).await?;
    Ok(kept)
}

/// The input path of the input codec as the bus task left it, with the clock gates that its open kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// The codec holds no step of this run, or it refused one.
    Closed,
    Stopped {
        kept: u8,
    },
    Running {
        kept: u8,
    },
}

impl Input {
    /// Brings the path to what the microphones page asks for and answers what the path is then.
    ///
    /// A closed codec walks its open, format, and start sequences, and a stopped one walks its start sequence.
    /// A refused step closes the codec and drops its kept clock gates, so the next ask opens it again.
    pub async fn serve(&mut self, codec: &mut impl CaptureIo, wanted: bool) -> CodecPath {
        let walked = match (wanted, *self) {
            (true, Self::Running { kept }) | (false, Self::Stopped { kept }) => Ok(Some(kept)),
            (false, Self::Closed) => Ok(None),
            (true, Self::Stopped { kept }) => walk(codec, &es7210::START, Some(kept)).await,
            (true, Self::Closed) => open(codec).await.map(Some),
            (false, Self::Running { kept }) => walk(codec, &es7210::STOP, Some(kept)).await,
        };
        match (walked, wanted) {
            (Ok(Some(kept)), true) => {
                *self = Self::Running { kept };
                CodecPath::Running
            }
            (Ok(Some(kept)), false) => {
                *self = Self::Stopped { kept };
                CodecPath::Stopped
            }
            (Ok(None), false) => CodecPath::Stopped,
            (Ok(None), true) | (Err(CaptureFault), true | false) => {
                *self = Self::Closed;
                CodecPath::Failed
            }
        }
    }

    /// Serves an ask of the audio task that waits, and answers it.
    pub async fn serve_waiting(&mut self, system: &System, codec: &mut impl CaptureIo) {
        if let Some(wanted) = system.input_asks.try_take() {
            let path = self.serve(codec, wanted).await;
            system.input_answers.signal(path);
        }
    }
}
