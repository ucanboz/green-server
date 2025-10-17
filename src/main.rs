use axum::{
    extract::Extension,
    routing::get,
    Json, Router,
};
use serde::Serialize;
use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use tower_http::services::ServeDir;

mod error;
mod mqtt;
use error::ServerError;
use mqtt::spawn_mqtt_listener;

// -------------------------------
// Shared Data Model
// -------------------------------
#[derive(Serialize, Clone)]
pub struct SensorData {
    pub temperature: f32,
    pub humidity: f32,
}

// -------------------------------
// Entry Point
// -------------------------------
#[tokio::main]
async fn main() -> Result<(), ServerError> {
    // Shared application state
    let sensor_data = Arc::new(Mutex::new(SensorData {
        temperature: 0.0,
        humidity: 0.0,
    }));

    // Start MQTT listener in background
    spawn_mqtt_listener(Arc::clone(&sensor_data)).await?;

    // Define routes
    let app = Router::new()
        .route("/api/data", get(get_sensor_data))
        .fallback_service(ServeDir::new("public"))
        .layer(Extension(sensor_data));

    let addr = SocketAddr::from(([127, 0, 0, 1], 9002));
    println!("📡 HTTP server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

// -------------------------------
// HTTP Route Handlers
// -------------------------------
async fn get_sensor_data(
    Extension(sensor_data): Extension<Arc<Mutex<SensorData>>>,
) -> Json<SensorData> {
    let data = sensor_data.lock().unwrap().clone();
    Json(data)
}
