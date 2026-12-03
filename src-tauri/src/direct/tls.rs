use axum_server::tls_rustls::RustlsConfig;
use rustls::{
    client::{danger::ServerCertVerifier, WebPkiServerVerifier},
    pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer, ServerName, UnixTime},
    RootCertStore, ServerConfig,
};
use std::{
    net::{IpAddr, Ipv4Addr},
    path::Path,
    sync::Arc,
    time::Duration,
};
use zeroize::Zeroizing;

pub(super) struct Identity {
    pub config: RustlsConfig,
    pub not_after: u64,
}

pub(super) async fn resolves_to(host: &str, ip: Ipv4Addr) -> Result<(), String> {
    let mut resolved =
        tokio::time::timeout(Duration::from_secs(5), tokio::net::lookup_host((host, 0)))
            .await
            .map_err(|_| "Tiempo de resolución del nombre TLS agotado")?
            .map_err(|_| "El nombre TLS no se resuelve en Windows")?
            .peekable();
    if resolved.peek().is_none() || resolved.any(|addr| addr.ip() != IpAddr::V4(ip)) {
        return Err("El nombre TLS debe resolver únicamente a la IPv4 seleccionada".into());
    }
    Ok(())
}

pub(super) async fn load(cert: &Path, key: &Path, host: &str) -> Result<Identity, String> {
    let cert = tokio::fs::read(cert).await.map_err(|e| e.to_string())?;
    let key = Zeroizing::new(tokio::fs::read(key).await.map_err(|e| e.to_string())?);
    public_identity(&cert, &key, host)
}

pub(super) fn public_identity(cert: &[u8], key: &[u8], host: &str) -> Result<Identity, String> {
    configure(cert, key, host, public_roots(), UnixTime::now())
}

pub(super) fn public_roots() -> RootCertStore {
    RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    }
}

pub(super) fn configure(
    cert: &[u8],
    key: &[u8],
    host: &str,
    roots: RootCertStore,
    now: UnixTime,
) -> Result<Identity, String> {
    let chain = CertificateDer::pem_slice_iter(cert)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let (leaf, intermediates) = chain.split_first().ok_or("Falta el certificado TLS")?;
    let server_name = ServerName::try_from(host).map_err(|e| e.to_string())?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .build()
        .map_err(|e| e.to_string())?
        .verify_server_cert(leaf, intermediates, &server_name, &[], now)
        .map_err(|e| format!("Certificado HTTPS no verificable para {host}: {e}"))?;
    let not_after = chain
        .iter()
        .map(|der| {
            let (_, cert) = x509_parser::parse_x509_certificate(der)
                .map_err(|_| "No se puede leer la caducidad TLS")?;
            u64::try_from(cert.validity().not_after.timestamp())
                .map_err(|_| "Fecha de caducidad TLS no válida")
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .min()
        .ok_or("Falta el certificado TLS")?;

    let private_key = PrivateKeyDer::from_pem_slice(key).map_err(|e| e.to_string())?;
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(chain, private_key)
        .map_err(|e| format!("Certificado/clave HTTPS inválidos: {e}"))?;
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(Identity {
        config: RustlsConfig::from_config(Arc::new(config)),
        not_after,
    })
}
