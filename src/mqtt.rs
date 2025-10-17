use crate::{error::ServerError, SensorData};
use rumqttc::{AsyncClient, Event, Incoming, MqttOptions, QoS};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{task, time};

// MQTT topic constants
const TEMP_TOPIC: &str = "sensor/temperature";
const HUMID_TOPIC: &str = "sensor/humidity";

/// Spawn a background MQTT listener task.
///
/// This handles subscriptions, reconnections, and shared state updates.
pub async fn spawn_mqtt_listener(sensor_data: Arc<Mutex<SensorData>>) -> Result<(), ServerError> {
    task::spawn(async move {
        loop {
            match run_mqtt_client(Arc::clone(&sensor_data)).await {
                Ok(_) => break, // normally exits (e.g., on shutdown)
                Err(e) => {
                    eprintln!("⚠️ MQTT connection error: {e}. Retrying in 3s...");
                    time::sleep(Duration::from_secs(3)).await;
                }
            }
        }
    });

    Ok(())
}

/// Core MQTT client logic — connects, subscribes, and listens for messages.
async fn run_mqtt_client(sensor_data: Arc<Mutex<SensorData>>) -> Result<(), ServerError> {
    let mut mqttoptions = MqttOptions::new("green-server", "localhost", 1883);
    mqttoptions.set_keep_alive(Duration::from_secs(5));

    let (client, mut eventloop) = AsyncClient::new(mqttoptions, 10);

    // Subscribe to topics
    client.subscribe(TEMP_TOPIC, QoS::AtMostOnce).await?;
    client.subscribe(HUMID_TOPIC, QoS::AtMostOnce).await?;
    println!("✅ Subscribed to MQTT topics.");

    // Listen for incoming messages
    while let Ok(notification) = eventloop.poll().await {
        if let Event::Incoming(Incoming::Publish(publish)) = notification {
            let payload = String::from_utf8_lossy(&publish.payload);
            let mut data = sensor_data.lock().unwrap();

            match publish.topic.as_str() {
                TEMP_TOPIC => {
                    if let Ok(val) = payload.parse::<f32>() {
                        data.temperature = val;
                    }
                }
                HUMID_TOPIC => {
                    if let Ok(val) = payload.parse::<f32>() {
                        data.humidity = val;
                    }
                }
                _ => {}
            }
        }
    }

    Ok(())
}
