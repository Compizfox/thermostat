mod config;
mod pid;
mod thermostat;

use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use serde_json::Value;
use std::time::Duration;
use tokio::sync::watch;

use crate::config::parse_config;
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

    // Shared state
    let (tx, mut rx) = watch::channel(State::default());

    let options = MqttOptions::new("thermostat", config.mqtt.host, config.mqtt.port);
    let (client, mut eventloop) = AsyncClient::new(options, 10);

    for topic in [
        &config.topics.room_temperature,
        &config.topics.outside_temperature,
        &config.topics.setpoint_temperature,
        &config.topics.control_value_temperature,
    ] {
        client.subscribe(topic, QoS::AtLeastOnce).await.unwrap()
    }

    // Clone topics to move into async task
    let topics = config.topics.clone();
    tokio::spawn(async move {
        loop {
            match eventloop.poll().await {
                Ok(Event::Incoming(Packet::Publish(p))) => {
                    println!("[MQTT] Received message with topic: {}", p.topic);

                    if p.topic == topics.room_temperature {
                        tx.send_modify(|state| {
                            state.room_temperature = parse_float_message(&p.payload);
                        });
                    } else if p.topic == topics.outside_temperature {
                        tx.send_modify(|state| {
                            state.outside_temperature = parse_json_message(&p.payload);
                        });
                    } else if p.topic == topics.setpoint_temperature {
                        tx.send_modify(|state| {
                            state.setpoint_temperature = parse_float_message(&p.payload);
                        });
                    } else if p.topic == topics.control_value_temperature {
                        tx.send_modify(|state| {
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

    // Wait some time for the state to get initialized
    tokio::time::sleep(Duration::from_secs(1)).await;

    let mut thermostat = Thermostat::new(
        config.pid.K_p,
        config.pid.K_i,
        config.pid.K_d,
        config.pid.K_ff,
        config.pid.cv_min,
        config.pid.cv_max,
        rx.borrow().control_value_temperature.unwrap_or(0.0),
        config.pid.dt,
    );
    println!("Created thermostat with {:?}", thermostat);

    // Controller loop
    let mut interval = tokio::time::interval(Duration::from_secs(config.pid.dt as u64));
    loop {
        interval.tick().await;

        let state = rx.borrow();
        println!("{:?}", *state);
        if let (Some(room_temp), Some(setpoint_temp), Some(outside_temp)) = (
            state.room_temperature,
            state.setpoint_temperature,
            state.outside_temperature,
        ) {
            let cv = thermostat.run(room_temp, setpoint_temp, outside_temp);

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
                    std::format!("CS={:.2}", cv),
                )
                .await
                .unwrap();

            let (p_term, i_term, d_term, ff_term) = thermostat.get_terms();
            println!(
                "[PID] P={}, I={}, D={}, FF={}",
                p_term, i_term, d_term, ff_term
            );

            client
                .publish(
                    &config.topics.p_term,
                    QoS::AtLeastOnce,
                    false,
                    p_term.to_string(),
                )
                .await
                .unwrap();
            client
                .publish(
                    &config.topics.i_term,
                    QoS::AtLeastOnce,
                    false,
                    i_term.to_string(),
                )
                .await
                .unwrap();
            client
                .publish(
                    &config.topics.d_term,
                    QoS::AtLeastOnce,
                    false,
                    d_term.to_string(),
                )
                .await
                .unwrap();
            client
                .publish(
                    &config.topics.ff_term,
                    QoS::AtLeastOnce,
                    false,
                    ff_term.to_string(),
                )
                .await
                .unwrap();
        }
    }
}

fn parse_float_message(payload: &[u8]) -> Option<f64> {
    std::str::from_utf8(payload)
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
}

fn parse_json_message(payload: &[u8]) -> Option<f64> {
    let json: Value = serde_json::from_slice(payload).unwrap();
    json["temperature"].as_f64()
}
