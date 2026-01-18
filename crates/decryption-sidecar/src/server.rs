//! gRPC server implementation.

use crate::config::SidecarConfig;
use crate::proto::sidecar::decryption_service_server::DecryptionServiceServer;
use crate::service::DecryptionServiceImpl;
use std::path::Path;
use tonic::transport::Server;
use tracing::info;

/// Start the gRPC server.
pub async fn start_server(config: SidecarConfig) -> Result<(), Box<dyn std::error::Error>> {
    // Create the decryption service
    let service = DecryptionServiceImpl::new(&config.encryption).await?;

    let listen_addr = &config.server.listen_addr;

    if let Some(socket_path) = listen_addr.strip_prefix("unix://") {
        // Unix domain socket
        start_unix_server(socket_path, service).await
    } else {
        // TCP socket
        start_tcp_server(listen_addr, service).await
    }
}

/// Start server on TCP socket.
async fn start_tcp_server(
    addr: &str,
    service: DecryptionServiceImpl,
) -> Result<(), Box<dyn std::error::Error>> {
    let addr = addr.parse()?;

    info!("Starting Decryption Sidecar on {}", addr);

    Server::builder()
        .add_service(DecryptionServiceServer::new(service))
        .serve(addr)
        .await?;

    Ok(())
}

/// Start server on Unix domain socket.
#[cfg(unix)]
async fn start_unix_server(
    socket_path: &str,
    service: DecryptionServiceImpl,
) -> Result<(), Box<dyn std::error::Error>> {
    use tokio::net::UnixListener;
    use tokio_stream::wrappers::UnixListenerStream;

    // Remove existing socket file
    let path = Path::new(socket_path);
    if path.exists() {
        std::fs::remove_file(path)?;
    }

    // Create parent directory if needed
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let listener = UnixListener::bind(socket_path)?;
    let stream = UnixListenerStream::new(listener);

    info!("Starting Decryption Sidecar on unix://{}", socket_path);

    Server::builder()
        .add_service(DecryptionServiceServer::new(service))
        .serve_with_incoming(stream)
        .await?;

    Ok(())
}

#[cfg(not(unix))]
async fn start_unix_server(
    _socket_path: &str,
    _service: DecryptionServiceImpl,
) -> Result<(), Box<dyn std::error::Error>> {
    Err("Unix domain sockets are not supported on this platform".into())
}
