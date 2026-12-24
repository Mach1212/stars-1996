use stars_protocol::{Answer, Ask};

use crate::world::World;

/// Something asked of the server that a window waits for.
#[derive(Default)]
pub struct Waiting(Option<u32>);

impl Waiting {
    pub fn ask(&mut self, world: &mut World, ask: Ask) {
        self.0 = Some(world.online.ask(ask));
    }

    #[must_use]
    pub fn is_on(&self) -> bool {
        self.0.is_some()
    }

    /// The answer, once it is there.
    pub fn check(&mut self, world: &mut World) -> Option<Result<Answer, String>> {
        let answer = world.online.answer(self.0?)?;
        self.0 = None;
        Some(answer)
    }
}
