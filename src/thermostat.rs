use crate::pid::PID;

#[derive(Debug)]
pub struct Thermostat {
    pid: PID,
    K_ff: f64,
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
        a: f64,
    ) -> Self {
        Self {
            pid: PID::new(K_p, K_i, K_d, cv_min, cv_max, cv_last, dt, a),
            K_ff,
        }
    }

    pub async fn tick(&mut self, room_temp: f64, setpoint_temp: f64, outside_temp: f64) -> f64 {
        self.pid
            .tick(
                setpoint_temp,
                room_temp,
                self.ff_model(room_temp, setpoint_temp, outside_temp),
            )
            .await
    }

    pub fn get_terms(&self) -> (f64, f64, f64, f64) {
        self.pid.get_terms()
    }

    fn ff_model(&self, room_temp: f64, setpoint_temp: f64, outside_temp: f64) -> f64 {
        // Feed-forward model is simply the temperature difference for now
        // This temperature difference is proportional to the heat loss, so it represents the
        // steady-state heating required for the setpoint.
        // TODO: Take into account further weather, e.g. wind
        self.K_ff * (setpoint_temp - outside_temp) + setpoint_temp
    }
}
