mod config;
mod influxdb;
mod pid;
mod thermostat;

use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::watch;

use crate::config::parse_config;
use crate::influxdb::InfluxDBClient;
use crate::thermostat::Thermostat;

#[derive(Default, Debug)]
struct State {
    room_temperature: Option<f64>,
    outside_temperature: Option<f64>,
    setpoint_temperature: Option<f64>,
    control_value_temperature: Option<f64>,
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let config = parse_config();

    let mqtt_options = MqttOptions::new(config.mqtt.id, config.mqtt.host, config.mqtt.port);
    let (client, mut eventloop) = AsyncClient::new(mqtt_options, 10);

    for topic in [
        &config.topics.room_temperature,
        &config.topics.outside_temperature,
        &config.topics.setpoint_temperature,
        &config.topics.control_value_temperature,
    ] {
        client.subscribe(topic, QoS::AtLeastOnce).await.unwrap()
    }

    // Shared state
    let (state_tx, state_rx) = watch::channel(State::default());

    // Clone topics to move into async task
    let topics = config.topics.clone();

    // Create MQTT listener task
    tokio::spawn(async move {
        loop {
            match eventloop.poll().await {
                Ok(Event::Incoming(Packet::Publish(p))) => {
                    println!("[MQTT] Received message with topic: {}", p.topic);

                    if p.topic == topics.room_temperature {
                        state_tx.send_modify(|state| {
                            state.room_temperature = parse_float_message(&p.payload);
                        });
                    } else if p.topic == topics.outside_temperature {
                        state_tx.send_modify(|state| {
                            state.outside_temperature = parse_json_message(&p.payload);
                        });
                    } else if p.topic == topics.setpoint_temperature {
                        state_tx.send_modify(|state| {
                            state.setpoint_temperature = parse_float_message(&p.payload);
                        });
                    } else if p.topic == topics.control_value_temperature {
                        state_tx.send_modify(|state| {
                            state.control_value_temperature = parse_float_message(&p.payload);
                        })
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    eprintln!("[MQTT] Error: {e}");
                }
            }
        }
    });

    // Create InfluxDB writer task if defined in config
    let influxdb_tx = config.influxdb.map(|influxdb_options| {
        let (tx, mut rx) = tokio::sync::mpsc::channel(32);

        tokio::spawn(async move {
            let client = InfluxDBClient::new(
                influxdb_options.url,
                influxdb_options.database,
                influxdb_options.username,
                influxdb_options.password,
            );

            while let Some(fields) = rx.recv().await {
                if let Err(e) = client.write(&influxdb_options.measurement, fields).await {
                    eprintln!("[InfluxDB] Error writing to InfluxDB server: {e}");
                };
            }
        });

        tx
    });

    // Wait some time for the state to get initialized
    tokio::time::sleep(Duration::from_secs(1)).await;

    let mut thermostat = Thermostat::new(
        config.pid.K_p,
        config.pid.K_i,
        config.pid.K_d,
        config.pid.K_ff,
        config.pid.cv_min,
        config.pid.cv_max,
        state_rx.borrow().control_value_temperature.unwrap_or(0.0),
        config.pid.dt,
        config.pid.alpha,
    );
    println!("Created thermostat with {thermostat:?}");

    // Controller loop
    loop {
        let state = state_rx.borrow();
        println!("{:?}", *state);

        if let (Some(room_temp), Some(setpoint_temp), Some(outside_temp)) = (
            state.room_temperature,
            state.setpoint_temperature,
            state.outside_temperature,
        ) {
            // Immediately drop borrowed state since it holds a read lock on the channel's inner
            // value. If we don't do this the runtime may deadlock
            drop(state);
            let cv = thermostat.tick(room_temp, setpoint_temp, outside_temp).await;

            client
                .publish(
                    &config.topics.control_value_temperature,
                    QoS::AtLeastOnce,
                    true,
                    cv.to_string(),
                )
                .await
                .unwrap();
            client
                .publish(
                    &config.topics.otgw_control,
                    QoS::AtLeastOnce,
                    false,
                    format!("CS={cv:.2}"),
                )
                .await
                .unwrap();

            let (p_term, i_term, d_term, ff_term) = thermostat.get_terms();
            println!("[PID] P={p_term}, I={i_term}, D={d_term}, FF={ff_term}");

            if let Some(tx) = &influxdb_tx {
                tx.send(HashMap::from([
                    ("P", p_term),
                    ("I", i_term),
                    ("D", d_term),
                    ("FF", ff_term),
                ]))
                .await
                .unwrap();
            }
        }
    }
}

fn parse_float_message(payload: &[u8]) -> Option<f64> {
    std::str::from_utf8(payload).ok().and_then(|s| s.parse::<f64>().ok())
}

fn parse_json_message(payload: &[u8]) -> Option<f64> {
    let json: Value = serde_json::from_slice(payload).unwrap();
    json["temperature"].as_f64()
}
