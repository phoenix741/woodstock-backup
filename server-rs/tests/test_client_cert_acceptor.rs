//! The client API identifies agents by their TLS certificate.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::{routing::get, Extension, Router};
use axum_server::{tls_rustls::RustlsAcceptor, tls_rustls::RustlsConfig, Handle};
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};
use rustls::{server::WebPkiClientVerifier, RootCertStore, ServerConfig};
use woodstock_server_rs::client_api::auth::{ClientCertAcceptor, TlsData};

#[tokio::test]
async fn the_certificate_of_the_client_reaches_the_handler() {
    // rustls deprecates `ring` to push aws-lc-rs; switching provider is out of scope.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let ca_key = KeyPair::generate().unwrap();
    let mut ca_params = CertificateParams::new(Vec::new()).unwrap();
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca = ca_params.self_signed(&ca_key).unwrap();
    let issuer = Issuer::new(ca_params, ca_key);
    let signed = |name: &str| {
        let key = KeyPair::generate().unwrap();
        let cert = CertificateParams::new(vec![name.to_string()])
            .unwrap()
            .signed_by(&key, &issuer)
            .unwrap();
        (cert, key)
    };
    let (server_cert, server_key) = signed("localhost");
    let (client_cert, client_key) = signed("agent");

    let mut roots = RootCertStore::empty();
    roots.add(ca.der().clone()).unwrap();
    #[allow(deprecated)]
    let verifier = WebPkiClientVerifier::builder(Arc::new(roots))
        .build()
        .unwrap();
    #[allow(deprecated)]
    let config = ServerConfig::builder()
        .with_client_cert_verifier(verifier)
        .with_single_cert(
            vec![CertificateDer::from_pem_slice(server_cert.pem().as_bytes()).unwrap()],
            PrivateKeyDer::from_pem_slice(server_key.serialize_pem().as_bytes()).unwrap(),
        )
        .unwrap();

    let app = Router::new().route(
        "/",
        get(|Extension(tls): Extension<TlsData>| async move {
            let certificates = tls.peer_certificates.unwrap_or_default();
            certificates
                .first()
                .map(|cert| cert.to_vec())
                .unwrap_or_default()
        }),
    );
    let handle = Handle::<SocketAddr>::new();
    let server = axum_server::bind("127.0.0.1:0".parse().unwrap())
        .handle(handle.clone())
        .acceptor(ClientCertAcceptor::new(RustlsAcceptor::new(
            RustlsConfig::from_config(Arc::new(config)),
        )))
        .serve(app.into_make_service());
    tokio::spawn(server);
    let address = handle.listening().await.unwrap();

    let identity = client_cert.pem() + &client_key.serialize_pem();
    let client = reqwest::Client::builder()
        .tls_certs_only([reqwest::Certificate::from_pem(ca.pem().as_bytes()).unwrap()])
        .identity(reqwest::Identity::from_pem(identity.as_bytes()).unwrap())
        .build()
        .unwrap();
    let body = client
        .get(format!("https://localhost:{}/", address.port()))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();

    assert_eq!(body.as_ref(), client_cert.der().as_ref());
}
