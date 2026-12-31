#[derive(Debug, Clone, Copy)]
pub struct Faults {
    pub loss: f64,
    pub duplication: f64,
    pub max_delay: u64,
    pub crash: f64,
    pub crash_during_step: f64,
    pub restart: f64,
    pub isolation: f64,
    pub reconnection: f64,
    pub forgets_votes: bool,
}

impl Faults {
    pub fn none() -> Self {
        Self {
            loss: 0.0,
            duplication: 0.0,
            max_delay: 1,
            crash: 0.0,
            crash_during_step: 0.0,
            restart: 0.0,
            isolation: 0.0,
            reconnection: 0.0,
            forgets_votes: false,
        }
    }

    pub fn severe() -> Self {
        Self {
            loss: 0.1,
            duplication: 0.1,
            max_delay: 15,
            crash: 0.005,
            crash_during_step: 0.02,
            restart: 0.1,
            isolation: 0.005,
            reconnection: 0.05,
            forgets_votes: false,
        }
    }
}
