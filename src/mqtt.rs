use crate::{error::ServerError, SensorData};
use rumqttc::{AsyncClient, Event, Incoming, MqttOptions, QoS};
use std::time::Duration;
use tokio::{
    sync::{mpsc::{unbounded_channel, UnboundedSender}, RwLock},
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
const SETTINGS_MIN_MOISTURE_TOPIC: &str = "settings/min_moisture";
const SETTINGS_IRRIGATION_TOPIC: &str = "settings/irrigation_enabled";

/// Spawn a background MQTT listener task.
/// The task updates `sensor_data` on incoming sensor messages and
/// publishes when it receives MqttCommand via the returned sender.
pub async fn spawn_mqtt_listener(
    sensor_data: std::sync::Arc<RwLock<SensorData>>,
) -> Result<CmdSender, ServerError> {
    let (tx, mut rx) = unbounded_channel::<MqttCommand>();

    // Move clones into the background task
    let sensor_data_task = std::sync::Arc::clone(&sensor_data);

    task::spawn(async move {
        loop {
            // configure mqtt options
            let mut mqttoptions = MqttOptions::new("green-server", "localhost", 1883);
            mqttoptions.set_keep_alive(Duration::from_secs(5));

            let (client, mut eventloop) = AsyncClient::new(mqttoptions, 10);

            // Attempt subscriptions (ignore errors here, eventloop will surface issues)
            let _ = client.subscribe(TEMP_TOPIC, QoS::AtMostOnce).await;
            let _ = client.subscribe(HUMID_TOPIC, QoS::AtMostOnce).await;
            let _ = client.subscribe(SOIL_MOISTURE_TOPIC, QoS::AtMostOnce).await;
            println!("✅ Subscribed to MQTT topics.");

            // Process incoming MQTT events and commands concurrently
            loop {
                tokio::select! {
                    ev = eventloop.poll() => {
                        match ev {
                            Ok(Event::Incoming(Incoming::Publish(publish))) => {
                                let payload = String::from_utf8_lossy(&publish.payload).to_string();
                                // use async write lock (non-blocking)
                                let mut data = sensor_data_task.write().await;
                                match publish.topic.as_str() {
                                    TEMP_TOPIC => {
                                        if let Ok(v) = payload.parse::<f32>() { data.temperature = v; }
                                    }
                                    HUMID_TOPIC => {
                                        if let Ok(v) = payload.parse::<f32>() { data.humidity = v; }
                                    }
                                    SOIL_MOISTURE_TOPIC => {
                                        if let Ok(v) = payload.parse::<f32>() { data.soil_moisture = v; }
                                    }
                                    _ => {}
                                }
                            }
                            Ok(_) => { /* other events ignored */ }
                            Err(e) => {
                                eprintln!("⚠️ MQTT eventloop error: {e}. Will attempt reconnect...");
                                // break inner loop to recreate client and retry connection
                                break;
                            }
                        }
                    }

                    cmd = rx.recv() => {
                        match cmd {
                            Some(MqttCommand::SetMinMoisture(v)) => {
                                let payload = v.to_string();
                                // fire-and-forget publish; log on error
                                if let Err(e) = client.publish(SETTINGS_MIN_MOISTURE_TOPIC, QoS::AtLeastOnce, false, payload).await {
                                    eprintln!("⚠️ Failed to publish min_moisture: {:?}", e);
                                }
                            }
                            Some(MqttCommand::SetIrrigationEnabled(enabled)) => {
                                let payload = enabled.to_string(); // "true"/"false"
                                if let Err(e) = client.publish(SETTINGS_IRRIGATION_TOPIC, QoS::AtLeastOnce, false, payload).await {
                                    eprintln!("⚠️ Failed to publish irrigation_enabled: {:?}", e);
                                }
                            }
                            None => {
                                // all senders dropped -> shutdown loop and task
                                println!("mqtt: command sender dropped, shutting down mqtt task.");
                                return;
                            }
                        }
                    }
                } // tokio::select
            } // inner loop

            // wait before reconnecting to avoid tight loop
            time::sleep(Duration::from_secs(3)).await;
        } // outer reconnect loop
    });

    Ok(tx)
}