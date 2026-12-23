# Thermostat
A simple central heating thermostat, intended to replace a conventional hardware thermostat for use with an [OpenTherm Gateway](https://github.com/rvdbreemen/OTGW-firmware).

- Written in Rust
- Communicates over MQTT
- Uses PID control with outside temperature feed-forward action

## Dependencies

- rumqttc
- Tokio
- TOML
- Serde
