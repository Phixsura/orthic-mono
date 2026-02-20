//! OpenTelemetry distributed tracing and metrics integration.
//!
//! Provides distributed tracing and metrics support with:
//! - OTLP exporter (gRPC) for traces and metrics
//! - Trace context propagation
//! - Integration with tracing crate
//! - Dual export: Prometheus (for scraping) + OTLP (for push)
//!
//! # Example
//!
//! ```rust,ignore
//! use orthic_telemetry::otel::{init_tracing, init_otel_metrics, shutdown_tracing};
//!
//! // Initialize tracing with OTLP endpoint
//! init_tracing("orthic-gateway", "http://localhost:4317").await?;
//!
//! // Initialize OTLP metrics export (alongside Prometheus)
//! init_otel_metrics("orthic-gateway", "http://localhost:4317").await?;
//!
//! // Your application code with tracing spans...
//!
//! // Shutdown gracefully
//! shutdown_tracing();
//! ```

#[cfg(feature = "otel")]
use opentelemetry::trace::TracerProvider;
#[cfg(feature = "otel")]
use opentelemetry_otlp::WithExportConfig;
#[cfg(feature = "otel")]
use opentelemetry_sdk::{runtime, trace as sdktrace, Resource};
#[cfg(feature = "otel")]
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use std::sync::atomic::{AtomicBool, Ordering};

/// Global flag to track if OTLP metrics are initialized.
static OTEL_METRICS_INITIALIZED: AtomicBool = AtomicBool::new(false);

/// OpenTelemetry configuration.
#[derive(Debug, Clone)]
pub struct OtelConfig {
    /// Service name for tracing.
    pub service_name: String,
    /// OTLP endpoint (e.g., "http://localhost:4317").
    pub otlp_endpoint: String,
    /// Sample rate (0.0 to 1.0).
    pub sample_rate: f64,
    /// Enable console output alongside OTel.
    pub with_console: bool,
}

impl Default for OtelConfig {
    fn default() -> Self {
        Self {
            service_name: "orthic-gateway".to_string(),
            otlp_endpoint: "http://localhost:4317".to_string(),
            sample_rate: 1.0,
            with_console: true,
        }
    }
}

impl OtelConfig {
    pub fn new(service_name: impl Into<String>) -> Self {
        Self {
            service_name: service_name.into(),
            ..Default::default()
        }
    }

    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.otlp_endpoint = endpoint.into();
        self
    }

    pub fn with_sample_rate(mut self, rate: f64) -> Self {
        self.sample_rate = rate.clamp(0.0, 1.0);
        self
    }

    pub fn with_console(mut self, enabled: bool) -> Self {
        self.with_console = enabled;
        self
    }
}

/// Initialize OpenTelemetry tracing with OTLP exporter.
///
/// # Arguments
/// * `config` - OpenTelemetry configuration
///
/// # Returns
/// Result indicating success or failure
#[cfg(feature = "otel")]
pub async fn init_otel(config: OtelConfig) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use opentelemetry::KeyValue;

    // Build OTLP exporter
    let exporter = opentelemetry_otlp::SpanExporter::builder()
        .with_tonic()
        .with_endpoint(&config.otlp_endpoint)
        .build()?;

    // Build tracer provider with batching
    let tracer_provider = sdktrace::TracerProvider::builder()
        .with_batch_exporter(exporter, runtime::Tokio)
        .with_sampler(sdktrace::Sampler::TraceIdRatioBased(config.sample_rate))
        .with_resource(Resource::new(vec![KeyValue::new(
            "service.name",
            config.service_name.clone(),
        )]))
        .build();

    // Get tracer from provider
    let tracer = tracer_provider.tracer(config.service_name.clone());

    // Create OpenTelemetry tracing layer
    let otel_layer = tracing_opentelemetry::layer().with_tracer(tracer);

    // Build subscriber with optional console output
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    if config.with_console {
        tracing_subscriber::registry()
            .with(otel_layer)
            .with(tracing_subscriber::fmt::layer())
            .with(env_filter)
            .init();
    } else {
        tracing_subscriber::registry()
            .with(otel_layer)
            .with(env_filter)
            .init();
    }

    Ok(())
}

/// Shutdown OpenTelemetry tracing gracefully.
///
/// Should be called before application exit to flush pending traces.
#[cfg(feature = "otel")]
pub fn shutdown_otel() {
    opentelemetry::global::shutdown_tracer_provider();
}

/// Simple initialization helper.
///
/// # Arguments
/// * `service_name` - Name of the service
/// * `otlp_endpoint` - OTLP endpoint URL
#[cfg(feature = "otel")]
pub async fn init_tracing(
    service_name: &str,
    otlp_endpoint: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = OtelConfig::new(service_name).with_endpoint(otlp_endpoint);
    init_otel(config).await
}

/// Stub implementations when otel feature is disabled.
#[cfg(not(feature = "otel"))]
pub async fn init_otel(
    _config: OtelConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    Ok(())
}

#[cfg(not(feature = "otel"))]
pub fn shutdown_otel() {}

#[cfg(not(feature = "otel"))]
pub async fn init_tracing(
    _service_name: &str,
    _otlp_endpoint: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    Ok(())
}

/// OTLP Metrics configuration.
#[derive(Debug, Clone)]
pub struct OtelMetricsConfig {
    /// Service name for metrics.
    pub service_name: String,
    /// OTLP endpoint (e.g., "http://localhost:4317").
    pub otlp_endpoint: String,
    /// Export interval in seconds.
    pub export_interval_secs: u64,
    /// Additional resource attributes.
    pub resource_attributes: Vec<(String, String)>,
}

impl Default for OtelMetricsConfig {
    fn default() -> Self {
        Self {
            service_name: "orthic-gateway".to_string(),
            otlp_endpoint: "http://localhost:4317".to_string(),
            export_interval_secs: 15,
            resource_attributes: vec![],
        }
    }
}

impl OtelMetricsConfig {
    pub fn new(service_name: impl Into<String>) -> Self {
        Self {
            service_name: service_name.into(),
            ..Default::default()
        }
    }

    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.otlp_endpoint = endpoint.into();
        self
    }

    pub fn with_export_interval(mut self, secs: u64) -> Self {
        self.export_interval_secs = secs;
        self
    }

    pub fn with_attribute(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.resource_attributes.push((key.into(), value.into()));
        self
    }
}

/// Initialize OTLP metrics export.
///
/// This sets up a PeriodicReader that exports metrics to the OTLP endpoint.
/// Can be used alongside Prometheus scraping for dual export.
///
/// # Arguments
/// * `config` - OTLP metrics configuration
///
/// # Returns
/// Result indicating success or failure
#[cfg(feature = "otel")]
pub async fn init_otel_metrics(
    config: OtelMetricsConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use opentelemetry::KeyValue;
    use opentelemetry_otlp::MetricExporter;
    use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
    use std::time::Duration;

    // Prevent double initialization
    if OTEL_METRICS_INITIALIZED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    // Build resource attributes
    let mut attributes = vec![KeyValue::new("service.name", config.service_name.clone())];
    for (key, value) in config.resource_attributes {
        attributes.push(KeyValue::new(key, value));
    }

    // Build OTLP metrics exporter
    let exporter = MetricExporter::builder()
        .with_tonic()
        .with_endpoint(&config.otlp_endpoint)
        .build()?;

    // Build periodic reader
    let reader = PeriodicReader::builder(exporter, runtime::Tokio)
        .with_interval(Duration::from_secs(config.export_interval_secs))
        .build();

    // Build meter provider
    let provider = SdkMeterProvider::builder()
        .with_resource(Resource::new(attributes))
        .with_reader(reader)
        .build();

    // Set global meter provider
    opentelemetry::global::set_meter_provider(provider);

    tracing::info!(
        service_name = %config.service_name,
        endpoint = %config.otlp_endpoint,
        interval_secs = config.export_interval_secs,
        "OTLP metrics exporter initialized"
    );

    Ok(())
}

/// Simple OTLP metrics initialization helper.
///
/// # Arguments
/// * `service_name` - Name of the service
/// * `otlp_endpoint` - OTLP endpoint URL
#[cfg(feature = "otel")]
pub async fn init_metrics_otlp(
    service_name: &str,
    otlp_endpoint: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = OtelMetricsConfig::new(service_name).with_endpoint(otlp_endpoint);
    init_otel_metrics(config).await
}

/// Shutdown OTLP metrics gracefully.
#[cfg(feature = "otel")]
pub fn shutdown_otel_metrics() {
    if OTEL_METRICS_INITIALIZED.load(Ordering::SeqCst) {
        // MeterProvider shutdown is handled automatically when dropped
        OTEL_METRICS_INITIALIZED.store(false, Ordering::SeqCst);
    }
}

/// Check if OTLP metrics are initialized.
pub fn is_otel_metrics_initialized() -> bool {
    OTEL_METRICS_INITIALIZED.load(Ordering::SeqCst)
}

// Stub implementations when otel feature is disabled
#[cfg(not(feature = "otel"))]
pub async fn init_otel_metrics(
    _config: OtelMetricsConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    Ok(())
}

#[cfg(not(feature = "otel"))]
pub async fn init_metrics_otlp(
    _service_name: &str,
    _otlp_endpoint: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    Ok(())
}

#[cfg(not(feature = "otel"))]
pub fn shutdown_otel_metrics() {}
