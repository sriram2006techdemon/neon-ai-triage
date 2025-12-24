use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use tokio::net::TcpListener;
use uuid::Uuid;

use qrcode::QrCode;
use image::{Luma, ImageEncoder};
use image::codecs::png::PngEncoder;
use base64::{engine::general_purpose, Engine as _};
use chrono::Utc;
use tower_http::cors::{CorsLayer, Any};

// ---------- SHARED STATE ----------

type Store = Arc<Mutex<HospitalState>>;

struct HospitalState {
    triage_map: HashMap<String, TriageLevel>,
}

// ---------- DATA MODELS ----------

#[derive(Deserialize)]
struct PatientInput {
    name: String,
    age: u8,
    spo2: u8,
    heart_rate: u16,
}

#[derive(Serialize)]
struct PatientResponse {
    visit_id: String,
    triage: TriageLevel,
    reason: String,
    qr_code_base64: String,
}

#[derive(Serialize, Clone)]
enum TriageLevel {
    RED,
    ORANGE,
    YELLOW,
    GREEN,
}

// ---------- TRIAGE ----------

fn calculate_triage(spo2: u8, heart_rate: u16) -> (TriageLevel, String) {
    if spo2 < 90 {
        (TriageLevel::RED, "Oxygen level critically low".into())
    } else if heart_rate > 130 {
        (TriageLevel::ORANGE, "Heart rate very high".into())
    } else if heart_rate > 100 {
        (TriageLevel::YELLOW, "Heart rate elevated".into())
    } else {
        (TriageLevel::GREEN, "Vitals stable".into())
    }
}

// ---------- QR ----------

fn generate_qr_base64(data: &str) -> String {
    let code = QrCode::new(data).unwrap();
    let image = code.render::<Luma<u8>>().build();

    let mut buffer = Vec::new();
    let encoder = PngEncoder::new(&mut buffer);

    encoder
        .write_image(
            &image,
            image.width(),
            image.height(),
            image::ColorType::L8.into(),
        )
        .unwrap();

    general_purpose::STANDARD.encode(buffer)
}

// ---------- HANDLERS ----------

async fn health() -> &'static str {
    "Hospital Triage Backend is running"
}

async fn create_patient(
    State(store): State<Store>,
    Json(input): Json<PatientInput>,
) -> Json<PatientResponse> {
    let visit_id = Uuid::new_v4().to_string();
    let (triage, reason) = calculate_triage(input.spo2, input.heart_rate);
    let qr_code_base64 = generate_qr_base64(&visit_id);

    store
        .lock()
        .unwrap()
        .triage_map
        .insert(visit_id.clone(), triage.clone());

    Json(PatientResponse {
        visit_id,
        triage,
        reason,
        qr_code_base64,
    })
}

// ---------- MAIN ----------

#[tokio::main]
async fn main() {
    let store: Store = Arc::new(Mutex::new(HospitalState {
        triage_map: HashMap::new(),
    }));

    let app = Router::new()
        .route("/", get(health))
        .route("/patients", post(create_patient))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(store);

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    println!("🚑 Triage server running at http://{}", addr);

    let listener = TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
