use crate::{error::ServerError, SensorData};
use rumqttc::{AsyncClient, Event, Incoming, MqttOptions, QoS};
use std::time::Duration;
use std::sync::Arc;
use tokio::{
    sync::{mpsc::{unbounded_channel, UnboundedSender}, RwLock, broadcast::Sender as BroadcastSender},
    task, time,
};

#[derive(Debug)]
pub enum MqttCommand {
    SetMinMoisture(f32),
    SetIrrigationEnabled(bool),
}

pub type CmdSender = UnboundedSender<MqttCommand>;

// MQTT topic constants
const TEMP_TOPIC: &str = "sensor/temperature";
const HUMID_TOPIC: &str = "sensor/humidity";
const SOIL_MOISTURE_TOPIC: &str = "sensor/soil_moisture";
const WATER_LEVEL_TOPIC: &str = "sensor/water_level";
const SETTINGS_MIN_MOISTURE_TOPIC: &str = "settings/set/min_moisture";
const SETTINGS_IRRIGATION_TOPIC: &str = "settings/set/irrigation_enabled";
const ACT_SETTINGS_TOPIC: &str = "settings/act/#";

// MQTT topics for actuation confirmation
const ACT_IRRIGATION_TOPIC: &str = "settings/act/irrigation_enabled";
const ACT_MIN_MOISTURE_TOPIC: &str = "settings/act/min_moisture";

/// Spawn a background MQTT listener task.
/// Now accepts settings and a broadcast sender so incoming device state updates
/// (including ACT_SETTINGS_TOPIC) are applied to server settings and broadcast to SSE clients.
pub async fn spawn_mqtt_listener(
    sensor_data: Arc<RwLock<SensorData>>,
    settings: Arc<RwLock<crate::Settings>>,
    settings_tx: BroadcastSender<crate::Settings>,
) -> Result<CmdSender, ServerError> {
    let (tx, mut rx) = unbounded_channel::<MqttCommand>();

    let sensor_data_task = Arc::clone(&sensor_data);
    let settings_task = Arc::clone(&settings);
    let settings_tx_task = settings_tx.clone();

    task::spawn(async move {
        loop {
            let mut mqttoptions = MqttOptions::new("green-server", "localhost", 1883);
            mqttoptions.set_keep_alive(Duration::from_secs(5));

            let (client, mut eventloop) = AsyncClient::new(mqttoptions, 10);

            // subscribe sensor and settings/state topics
            let _ = client.subscribe(TEMP_TOPIC, QoS::AtMostOnce).await;
            let _ = client.subscribe(HUMID_TOPIC, QoS::AtMostOnce).await;
            let _ = client.subscribe(SOIL_MOISTURE_TOPIC, QoS::AtMostOnce).await;
            let _ = client.subscribe(WATER_LEVEL_TOPIC, QoS::AtMostOnce).await;
            let _ = client.subscribe(SETTINGS_MIN_MOISTURE_TOPIC, QoS::AtMostOnce).await;
            let _ = client.subscribe(SETTINGS_IRRIGATION_TOPIC, QoS::AtMostOnce).await;
            let _ = client.subscribe(ACT_SETTINGS_TOPIC, QoS::AtMostOnce).await;
            println!("✅ Subscribed to MQTT topics.");

            loop {
                tokio::select! {
                    ev = eventloop.poll() => {
                        match ev {
                            Ok(Event::Incoming(Incoming::Publish(publish))) => {
                                let payload = String::from_utf8_lossy(&publish.payload).to_string();
                                // println!("mqtt: received message on topic: {} with payload: {}", publish.topic, payload);

                                match publish.topic.as_str() {
                                    TEMP_TOPIC => {
                                        if let Ok(v) = payload.parse::<f32>() {
                                            let mut d = sensor_data_task.write().await;
                                            d.temperature = v;
                                        }
                                    }
                                    HUMID_TOPIC => {
                                        if let Ok(v) = payload.parse::<f32>() {
                                            let mut d = sensor_data_task.write().await;
                                            d.humidity = v;
                                        }
                                    }
                                    SOIL_MOISTURE_TOPIC => {
                                        if let Ok(v) = payload.parse::<f32>() {
                                            let mut d = sensor_data_task.write().await;
                                            d.soil_moisture = v;
                                        }
                                    }
                                    WATER_LEVEL_TOPIC => {
                                        if let Ok(v) = payload.parse::<f32>() {
                                            let mut d = sensor_data_task.write().await;
                                            d.water_level = v;
                                        }
                                    }
                                    // device published individual setting topics -> keep in sync
                                    SETTINGS_MIN_MOISTURE_TOPIC => {
                                        if let Ok(v) = payload.parse::<f32>() {
                                            let mut s = settings_task.write().await;
                                            s.min_moisture = v;
                                        }
                                    }
                                    SETTINGS_IRRIGATION_TOPIC => {
                                        let lower = payload.trim().to_lowercase();
                                        let parsed_bool = if lower == "true" { Some(true) } else if lower == "false" { Some(false) } else { None };
                                        if let Some(b) = parsed_bool {
                                            let mut s = settings_task.write().await;
                                            s.irrigation_enabled = b;
                                        }
                                    }
                                    // Handle actual settings updates from devices

                                    ACT_IRRIGATION_TOPIC => {
                                        let lower = payload.trim().to_lowercase();
                                        let parsed_bool = if lower == "true" { Some(true) } else if lower == "false" { Some(false) } else { None };
                                        // println!("mqtt: received ACT_SETTINGS irrigation_enabled payload: {}", payload);
                                        if let Some(b) = parsed_bool {
                                            let mut s = settings_task.write().await;
                                            s.irrigation_enabled = b;
                                            if let Err(e) = settings_tx_task.send(s.clone()) {
                                                eprintln!("mqtt: broadcast send error (no receivers): {:?}", e);
                                            } else {
                                                println!("mqtt: broadcasted irrigation_enabled from ACT_SETTINGS: {}", b);
                                            }
                                        }
                                    }

                                    ACT_MIN_MOISTURE_TOPIC => {
                                        if let Ok(v) = payload.parse::<f32>() {
                                            let mut s = settings_task.write().await;
                                            s.min_moisture = v;
                                            if let Err(e) = settings_tx_task.send(s.clone()) {
                                                eprintln!("mqtt: broadcast send error (no receivers): {:?}", e);
                                            } else {
                                                println!("mqtt: broadcasted min_moisture from ACT_SETTINGS: {}", v);
                                            }
                                        }
                                    }
                                    // ignore the default case for now
                                    _ => {}
                                }
                            }
                            Ok(_) => { /* other events ignored */ }
                            Err(e) => {
                                eprintln!("⚠️ MQTT eventloop error: {e}. Will attempt reconnect...");
                                break;
                            }
                        }
                    }

                    cmd = rx.recv() => {
                        match cmd {
                            Some(MqttCommand::SetMinMoisture(v)) => {
                                let payload = v.to_string();
                                if let Err(e) = client.publish(SETTINGS_MIN_MOISTURE_TOPIC, QoS::AtLeastOnce, false, payload).await {
                                    eprintln!("⚠️ Failed to publish min_moisture: {:?}", e);
                                }
                            }
                            Some(MqttCommand::SetIrrigationEnabled(enabled)) => {
                                let payload = enabled.to_string();
                                if let Err(e) = client.publish(SETTINGS_IRRIGATION_TOPIC, QoS::AtLeastOnce, false, payload).await {
                                    eprintln!("⚠️ Failed to publish irrigation_enabled: {:?}", e);
                                }
                            }
                            None => {
                                println!("mqtt: command sender dropped, shutting down mqtt task.");
                                return;
                            }
                        }
                    }
                } // tokio::select
            } // inner loop

            // backoff before reconnecting
            time::sleep(Duration::from_secs(3)).await;
        } // outer reconnect loop
    });

    Ok(tx)
}