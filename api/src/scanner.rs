//! Optional ClamAV INSTREAM scanning. Enabled deployments fail closed.
use crate::{
    error::{Error, Result},
    state::App,
};
use axum::http::StatusCode;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
pub async fn scan(app: &App, path: &std::path::Path) -> Result<()> {
    let Some(address) = &app.config.security.clamav_address else {
        return Ok(());
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(30),
        stream(address, path, app.config.uploads.max_file_bytes as u64),
    )
    .await
    {
        Ok(Ok(true)) => Ok(()),
        Ok(Ok(false)) => Err(Error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "The malware scanner rejected this upload.".into(),
        )),
        _ => Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Uploads are temporarily unavailable because the malware scanner is not ready.".into(),
        )),
    }
}
async fn stream(address: &str, path: &std::path::Path, maximum: u64) -> std::io::Result<bool> {
    let mut socket = tokio::net::TcpStream::connect(address).await?;
    socket.write_all(b"zINSTREAM\0").await?;
    let mut file = tokio::fs::File::open(path).await?;
    let mut buffer = [0u8; 65536];
    let mut sent = 0u64;
    loop {
        let count = file.read(&mut buffer).await?;
        if count == 0 {
            break;
        }
        sent += count as u64;
        if sent > maximum {
            return Err(std::io::Error::other("Scanner input limit"));
        }
        socket.write_all(&(count as u32).to_be_bytes()).await?;
        socket.write_all(&buffer[..count]).await?;
    }
    socket.write_all(&0u32.to_be_bytes()).await?;
    let mut reply = Vec::new();
    loop {
        let byte = socket.read_u8().await?;
        if byte == 0 {
            break;
        }
        if reply.len() >= 1024 {
            return Err(std::io::Error::other("Scanner response limit"));
        }
        reply.push(byte);
    }
    let reply = std::str::from_utf8(&reply)
        .map_err(|_| std::io::Error::other("Invalid scanner response"))?;
    if reply == "stream: OK" {
        Ok(true)
    } else if reply.starts_with("stream: ") && reply.ends_with(" FOUND") {
        Ok(false)
    } else {
        Err(std::io::Error::other("Scanner unavailable"))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn actual_framed_stream_and_fail_closed_protocol() {
        let path = std::env::temp_dir().join(format!("luma-scan-{}", uuid::Uuid::new_v4()));
        tokio::fs::write(&path, b"harmless protocol fixture")
            .await
            .unwrap();
        for (reply, expected) in [
            ("stream: OK\0", Some(true)),
            ("stream: Eicar-Test-Signature FOUND\0", Some(false)),
            ("stream: error ERROR\0", None),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut header = [0; 10];
                socket.read_exact(&mut header).await.unwrap();
                assert_eq!(&header, b"zINSTREAM\0");
                let mut bytes = Vec::new();
                loop {
                    let n = socket.read_u32().await.unwrap();
                    if n == 0 {
                        break;
                    }
                    let mut chunk = vec![0; n as usize];
                    socket.read_exact(&mut chunk).await.unwrap();
                    bytes.extend(chunk);
                }
                assert_eq!(bytes, b"harmless protocol fixture");
                socket.write_all(reply.as_bytes()).await.unwrap();
            });
            let result = stream(&address.to_string(), &path, 1024).await;
            assert_eq!(result.ok(), expected);
            server.await.unwrap();
        }
        tokio::fs::remove_file(path).await.unwrap();
    }
}
