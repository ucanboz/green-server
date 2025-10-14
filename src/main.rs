use axum::{routing::get, Json, Router};
use rand::Rng;
use serde::Serialize;
use std::net::SocketAddr;
use tower_http::services::ServeDir;

// The data structure for our simulated sensor reading.
// `Serialize` allows us to convert this struct into JSON.
#[derive(Serialize)]
struct SensorData {
    temperature: f32,
    humidity: f32,
}

#[tokio::main]
async fn main() {
    // Define the application routes.
    let app = Router::new()
        // A GET request to "/api/data" will be handled by the `get_sensor_data` function.
        .route("/api/data", get(get_sensor_data))
        // Serve static files (like index.html and script.js) from the "public" directory.
        .fallback_service(ServeDir::new("public"));

    // Define the address and port the server will listen on.
    let addr = SocketAddr::from(([127, 0, 0, 1], 9002));
    println!("📡 Listening on http://{}", addr);

    // Start the server.
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

// This function is the handler for the "/api/data" route.
// It generates random data and returns it as JSON.
async fn get_sensor_data() -> Json<SensorData> {
    let mut rng = rand::rng();

    // Simulate sensor readings.
    let data = SensorData {
        temperature: rng.random_range(18.0..25.0),
        humidity: rng.random_range(40.0..60.0),
    };

    // Return the data as a JSON response.
    Json(data)
}