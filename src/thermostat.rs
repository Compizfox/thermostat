use crate::pid::PID;

#[derive(Debug)]
pub struct Thermostat {
    pid: PID,
}

impl Thermostat {
    pub fn new(
        K_p: f64,
        K_i: f64,
        K_d: f64,
        K_ff: f64,
        cv_min: f64,
        cv_max: f64,
        cv_last: f64,
        dt: f64,
    ) -> Self {
        Self {
            pid: PID::new(K_p, K_i, K_d, K_ff, cv_min, cv_max, cv_last, dt),
        }
    }

    pub fn run(&mut self, room_temp: f64, setpoint_temp: f64, outside_temp: f64) -> f64 {
        self.pid.run(
            setpoint_temp,
            room_temp,
            Self::ff_model(room_temp, outside_temp),
        )
    }

    pub fn get_terms(&self) -> (f64, f64, f64, f64) {
        let state = self.pid.get_state();
        (state.p_term, state.i_term, state.d_term, state.ff_term)
    }

    fn ff_model(room_temp: f64, outside_temp: f64) -> f64 {
        // Feed-forward model is simply the temperature difference for now
        // This temperature difference is proportional to the heat loss, so it represents the
        // steady-state heating required.
        // Note that this is actually not pure feed-forward action, as the `room_temp` term is
        // feed-back.
        // TODO: Take into account further weather, e.g. wind
        room_temp - outside_temp
    }
}
