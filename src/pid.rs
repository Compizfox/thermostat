use tokio::time::{Duration, Interval, MissedTickBehavior, interval};

#[derive(Debug)]
pub struct PID {
    K_p: f64,
    K_i: f64,
    K_d: f64,

    cv_min: f64,
    cv_max: f64,
    cv_last: f64,

    interval: Interval,
    a: f64,
    state: Option<PIDState>,

    p_term: f64,
    i_term: f64,
    d_term: f64,
    ff_term: f64,
}

#[derive(Debug)]
struct PIDState {
    cv: f64,
    pv_last: f64,
    d_pv_last: f64,
    error_last: f64,
    integral: f64,
}

impl PID {
    pub fn new(K_p: f64, K_i: f64, K_d: f64, cv_min: f64, cv_max: f64, cv_last: f64, dt: f64, a: f64) -> Self {
        let mut interval = interval(Duration::from_secs(dt as u64));
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);

        Self {
            K_p,
            K_i: K_i * dt,
            K_d: K_d / dt,
            cv_min,
            cv_max,
            cv_last,
            interval,
            a,
            state: None,
            p_term: 0.0,
            i_term: 0.0,
            d_term: 0.0,
            ff_term: 0.0,
        }
    }

    pub async fn tick(&mut self, sp: f64, pv: f64, ff_term: f64) -> f64 {
        self.interval.tick().await;
        self.run(sp, pv, ff_term)
    }

    fn run(&mut self, sp: f64, pv: f64, ff_term: f64) -> f64 {
        // Back-calculate integral term based on last CV for bumpless transfer
        let integral = (self.cv_last - ff_term - self.K_p * (sp - pv)) / self.K_i;
        let state = self.state.get_or_insert(PIDState {
            cv: self.cv_last,
            pv_last: pv,
            d_pv_last: 0.0,
            error_last: sp - pv,
            integral,
        });

        // Proportional error
        let e = sp - pv;

        // Derivative (Derivative on Measurement)
        // Backwards difference, EWA smoothed
        let d_pv = (1.0 - self.a) * state.d_pv_last + self.a * (pv - state.pv_last);

        // Integral error
        let delta = (state.error_last + e) / 2.0; // Trapezoidal integration
        if (state.cv < self.cv_max || delta < 0.0) && (state.cv > self.cv_min || delta > 0.0) {
            // Anti-windup through conditional integration
            state.integral += delta;
        }

        self.p_term = self.K_p * e;
        self.i_term = self.K_i * state.integral;
        self.d_term = -self.K_d * d_pv;
        self.ff_term = ff_term;

        state.cv = (self.p_term + self.i_term + self.d_term + self.ff_term).clamp(self.cv_min, self.cv_max);
        state.pv_last = pv;
        state.error_last = e;
        state.d_pv_last = d_pv;

        state.cv
    }

    pub fn get_terms(&self) -> (f64, f64, f64, f64) {
        (self.p_term, self.i_term, self.d_term, self.ff_term)
    }
}
