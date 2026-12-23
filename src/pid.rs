#[derive(Debug)]
pub struct PID {
    K_p: f64,
    K_i: f64,
    K_d: f64,
    K_ff: f64,

    cv_min: f64,
    cv_max: f64,
    cv_last: f64,

    dt: f64,
    state: Option<PIDState>,
}

#[derive(Debug)]
pub struct PIDState {
    pub cv: f64,
    pub pv_last: f64,
    pub error_last: f64,
    pub integral: f64,

    pub p_term: f64,
    pub i_term: f64,
    pub d_term: f64,
    pub ff_term: f64,
}

impl PID {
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
            K_p,
            K_i: K_i * dt,
            K_d: K_d / dt,
            K_ff,
            cv_min,
            cv_max,
            cv_last,
            dt,
            state: None,
        }
    }

    pub fn run(&mut self, sp: f64, pv: f64, ffv: f64) -> f64 {
        // Back-calculate integral term based on last CV for bumpless transfer
        let integral = (self.cv_last - self.K_ff * ffv - self.K_p * (sp - pv)) / self.K_i;
        let state = self.state.get_or_insert(PIDState {
            cv: self.cv_last,
            pv_last: pv,
            error_last: sp - pv,
            integral,
            p_term: 0.0,
            i_term: 0.0,
            d_term: 0.0,
            ff_term: 0.0,
        });

        // Proportional error
        let e = sp - pv;

        // Derivative (Derivative on Measurement)
        let d_pv = pv - state.pv_last; // Backwards difference

        // Integral error
        let delta = (state.error_last + e) / 2.0; // Trapezoidal integration
        if (state.cv < self.cv_max || delta < 0.0) && (state.cv > self.cv_min || delta > 0.0) {
            // Anti-windup through conditional integration
            state.integral += delta;
        }

        state.p_term = self.K_p * e;
        state.i_term = self.K_i * state.integral;
        state.d_term = -self.K_d * d_pv;
        state.ff_term = self.K_ff * ffv;

        state.cv = (state.p_term + state.i_term + state.d_term + state.ff_term)
            .clamp(self.cv_min, self.cv_max);
        state.pv_last = pv;
        state.error_last = e;

        state.cv
    }

    pub fn get_state(&self) -> &PIDState {
        self.state.as_ref().expect("PID not initialized")
    }
}
