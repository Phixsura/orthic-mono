//! Export OpenAPI JSON specification to stdout or a file.
//!
//! Usage:
//!   cargo run --bin openapi-export --features openapi -p orthic-console
//!   cargo run --bin openapi-export --features openapi -p orthic-console -- -o spec.json

use orthic_console::api::openapi::ApiDoc;
use utoipa::OpenApi;

fn main() {
    let spec = ApiDoc::openapi()
        .to_pretty_json()
        .expect("failed to serialize OpenAPI spec");

    let args: Vec<String> = std::env::args().collect();
    match args.iter().position(|a| a == "-o") {
        Some(pos) if pos + 1 < args.len() => {
            let path = &args[pos + 1];
            std::fs::write(path, &spec).expect("failed to write spec file");
            eprintln!("OpenAPI spec written to {path}");
        }
        _ => print!("{spec}"),
    }
}
