use serde::Deserialize;
use std::fs;

#[derive(Deserialize)]
pub struct Config {
    pub mqtt: MQTTOptions,
    pub topics: TopicsOptions,
    pub pid: PIDOptions,
}
#[derive(Deserialize)]
pub struct MQTTOptions {
    pub host: String,
    pub port: u16,
}
#[derive(Deserialize, Clone)]
pub struct TopicsOptions {
    pub room_temperature: String,
    pub outside_temperature: String,
    pub setpoint_temperature: String,
    pub control_value_temperature: String,
    pub otgw_control: String,
    pub p_term: String,
    pub i_term: String,
    pub d_term: String,
    pub ff_term: String,
}
#[derive(Deserialize)]
pub struct PIDOptions {
    pub K_p: f64,
    pub K_i: f64,
    pub K_d: f64,
    pub K_ff: f64,
    pub dt: f64,
    pub cv_min: f64,
    pub cv_max: f64,
    pub alpha: f64,
}

pub fn parse_config() -> Config {
    toml::from_str(
        fs::read_to_string("config.toml")
            .expect("Could not read config.toml")
            .as_str(),
    )
    .expect("Could not parse config")
}
