use axum::{
    extract::State,
    http::StatusCode,
    response::sse::{Event, Sse},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{convert::Infallible, net::SocketAddr, sync::Arc};
use tokio::{
    sync::{broadcast, RwLock},
    net::UdpSocket,
    task,
};
use tokio_stream::wrappers::BroadcastStream;
use futures_util::StreamExt;
use tower_http::services::ServeDir;
use futures::stream::Stream;
use local_ip_address::local_ip;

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
    pub water_level: f32,
}

#[derive(Deserialize)]
struct IncomingPayload {
    min_moisture: Option<f32>,
    irrigation_enabled: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    pub min_moisture: f32,
    pub irrigation_enabled: bool,
}

#[derive(Clone)]
struct AppState {
    sensor_data: Arc<RwLock<SensorData>>,
    settings: Arc<RwLock<Settings>>,
    mqtt_cmd_sender: Option<CmdSender>,
    settings_tx: broadcast::Sender<Settings>,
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
        water_level: 0.0,
    }));

    let settings = Arc::new(RwLock::new(Settings {
        min_moisture: 30.0,
        irrigation_enabled: false,
    }));

    // create broadcast channel BEFORE spawning mqtt
    let (settings_tx, _) = tokio::sync::broadcast::channel::<Settings>(16);

    // pass settings and channel into spawn_mqtt_listener
    let mqtt_tx = spawn_mqtt_listener(
        Arc::clone(&sensor_data),
        Arc::clone(&settings),
        settings_tx.clone(),
    ).await?;

        // Spawn UDP discovery responder in the background
    task::spawn(async move {
        if let Err(e) = run_udp_discovery().await {
            eprintln!("UDP discovery failed: {}", e);
        }
    });

    let state = AppState {
        sensor_data: Arc::clone(&sensor_data),
        settings: Arc::clone(&settings),
        mqtt_cmd_sender: Some(mqtt_tx),
        settings_tx,
    };

    // Define routes and attach typed state
    let app = Router::new()
        .route("/api/data", get(get_sensor_data))
        .route("/api/settings", get(get_settings))
        .route("/api/din", post(handle_incoming_data))
        .route("/api/updates", get(sse_updates)) // SSE endpoint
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
async fn get_sensor_data(State(state): State<Arc<AppState>>) -> Json<SensorData> {
    let data = state.sensor_data.read().await.clone();
    Json(data)
}

async fn get_settings(State(state): State<Arc<AppState>>) -> Json<Settings> {
    let s = state.settings.read().await.clone();
    Json(s)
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

    // update settings and capture the new value while holding the lock
    let new_settings = {
        let mut s = state.settings.write().await;
        if let Some(v) = payload.min_moisture {
            s.min_moisture = v;
            if let Some(tx) = &state.mqtt_cmd_sender {
                let _ = tx.send(mqtt::MqttCommand::SetMinMoisture(v));
            }
        }
        if let Some(enabled) = payload.irrigation_enabled {
            s.irrigation_enabled = enabled;
            if let Some(tx) = &state.mqtt_cmd_sender {
                let _ = tx.send(mqtt::MqttCommand::SetIrrigationEnabled(enabled));
            }
        }
        s.clone() // clone while still holding the lock
    };

    // broadcast the new settings (ignore send error when no listeners)
    // let _ = state.settings_tx.send(new_settings.clone());

    Ok(Json(new_settings))
}

// SSE handler
async fn sse_updates(
    State(state): State<Arc<AppState>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.settings_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|res| async move {
        match res {
            Ok(s) => {
                let json = serde_json::to_string(&s).ok()?;
                Some(Ok(Event::default().data(json)))
            }
            Err(_) => None,
        }
    });
    Sse::new(stream)
}


async fn run_udp_discovery() -> anyhow::Result<()> {
    const PORT: u16 = 4210;

    let socket = UdpSocket::bind(("0.0.0.0", PORT)).await?;
    socket.set_broadcast(true)?;
    println!("📡 UDP discovery responder active on port {}", PORT);

    let mut buf = [0u8; 512];

    loop {
        let (len, src) = socket.recv_from(&mut buf).await?;
        let msg = String::from_utf8_lossy(&buf[..len]).trim().to_string();
        println!("📥 Received '{}' from {}", msg, src);

        if msg == "DISCOVER_MQTT" {
            // Get local IP (LAN address)
            let ip = local_ip().unwrap_or_else(|_| "127.0.0.1".parse().unwrap());
            let reply = format!("MQTT_BROKER_IP:{}", ip);
            socket.send_to(reply.as_bytes(), &src).await?;
            println!("📤 Replied '{}' to {}", reply, src);
        }
    }
}