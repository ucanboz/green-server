use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, sync::Arc};
use tokio::sync::RwLock;
use tower_http::services::ServeDir;

mod error;
mod mqtt;
use error::ServerError;
use mqtt::{spawn_mqtt_listener, CmdSender};

// -------------------------------
// Shared Data Model
// -------------------------------
#[derive(Serialize, Clone)]
pub struct SensorData {
    pub temperature: f32,
    pub humidity: f32,
    pub soil_moisture: f32,
}

#[derive(Deserialize)]
struct IncomingPayload {
    min_moisture: Option<f32>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Settings {
    min_moisture: f32,
}

#[derive(Clone)]
struct AppState {
    sensor_data: Arc<RwLock<SensorData>>,
    settings: Arc<RwLock<Settings>>,
    mqtt_cmd_sender: Option<CmdSender>,
}

// -------------------------------
// Entry Point
// -------------------------------
#[tokio::main]
async fn main() -> Result<(), ServerError> {
    // Shared application state
    let sensor_data = Arc::new(RwLock::new(SensorData {
        temperature: 0.0,
        humidity: 0.0,
        soil_moisture: 0.0,
    }));

    let settings = Arc::new(RwLock::new(Settings { min_moisture: 30.0 }));

    // Start MQTT listener in background and get command sender
    let mqtt_tx = spawn_mqtt_listener(Arc::clone(&sensor_data)).await?;

    let state = AppState {
        sensor_data: Arc::clone(&sensor_data),
        settings: Arc::clone(&settings),
        mqtt_cmd_sender: Some(mqtt_tx),
    };

    // Define routes and attach typed state
    let app = Router::new()
        .route("/api/data", get(get_sensor_data))
        .route("/api/din", post(handle_incoming_data))
        .fallback_service(ServeDir::new("public"))
        .with_state(Arc::new(state));

    let addr = SocketAddr::from(([0, 0, 0, 0], 9002));
    println!("📡 HTTP server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

// -------------------------------
// HTTP Route Handlers
// -------------------------------
async fn get_sensor_data(
    State(state): State<Arc<AppState>>,
) -> Json<SensorData> {
    let data = state.sensor_data.read().await.clone();
    Json(data)
}

async fn handle_incoming_data(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<IncomingPayload>,
) -> Result<Json<Settings>, StatusCode> {
    if let Some(v) = payload.min_moisture {
        if v < 0.0 || v > 100.0 {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    {
        let mut s = state.settings.write().await;
        if let Some(v) = payload.min_moisture {
            s.min_moisture = v;
            // publish to MQTT if sender exists (fire-and-forget)
            if let Some(tx) = &state.mqtt_cmd_sender {
                let _ = tx.send(mqtt::MqttCommand::SetMinMoisture(v));
            }
        }
    }

    let s = state.settings.read().await.clone();
    Ok(Json(s))
}