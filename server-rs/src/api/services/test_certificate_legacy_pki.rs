//! PKI created by the former NestJS server (`node-forge`): PKCS#1 CA keys, DN
//! ordered `CN, C, ST, L, O, OU` and encoded as `PrintableString`.
//!
//! The fixtures were produced with the `openssl` CLI, independently from the
//! code under test. They are throwaway test keys.

#[cfg(test)]
mod tests {
    use super::super::certificate::CertificateService;
    use rustls::pki_types::{pem::PemObject, CertificateDer};
    use std::path::Path;
    use std::sync::Arc;
    use tempfile::TempDir;
    use woodstock::config::{Configuration, ConfigurationPath};

    macro_rules! fixture {
        ($name:literal) => {
            ($name, include_str!(concat!("fixtures/legacy_pki/", $name)))
        };
    }

    const HOST_CA_KEY: (&str, &str) = fixture!("legacyhost_ca.key");
    const SERVER_CERT: (&str, &str) = fixture!("legacyhost_server.pem");
    const HTTPS_CERT: (&str, &str) = fixture!("legacyhost_https.pem");

    const CA_FILES: [(&str, &str); 4] = [
        fixture!("rootCA.pem"),
        fixture!("rootCA.key"),
        fixture!("legacyhost_ca.pem"),
        HOST_CA_KEY,
    ];

    /// Certificates of an existing host lacking the expected extended key usage.
    const HOST_FILES: [(&str, &str); 4] = [
        SERVER_CERT,
        fixture!("legacyhost_server.key"),
        HTTPS_CERT,
        fixture!("legacyhost_https.key"),
    ];

    /// A certificate directory holding the legacy fixtures.
    fn legacy_pki() -> (CertificateService, TempDir) {
        let dir = TempDir::new().unwrap();
        for (name, content) in CA_FILES.iter().chain(&HOST_FILES) {
            std::fs::write(dir.path().join(name), content).unwrap();
        }
        let config = Arc::new(Configuration {
            path: ConfigurationPath {
                certificates_path: dir.path().to_path_buf(),
                ..Default::default()
            },
            ..Default::default()
        });
        (CertificateService::new(config), dir)
    }

    /// Decodes the certificate stored in a PEM file.
    fn read_der(path: &Path) -> CertificateDer<'static> {
        CertificateDer::from_pem_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    /// Checks the signature of `{certificate}.pem` against `{ca}.pem`, and that
    /// its issuer is byte for byte the subject of that CA.
    fn assert_signed_by(dir: &Path, certificate: &str, ca: &str) {
        let certificate_der = read_der(&dir.join(format!("{certificate}.pem")));
        let ca_der = read_der(&dir.join(format!("{ca}.pem")));
        let (_, parsed) = x509_parser::parse_x509_certificate(&certificate_der).unwrap();
        let (_, parsed_ca) = x509_parser::parse_x509_certificate(&ca_der).unwrap();

        assert_eq!(
            parsed.issuer().as_raw(),
            parsed_ca.subject().as_raw(),
            "{certificate}: issuer differs from the subject of {ca}"
        );
        parsed
            .verify_signature(Some(parsed_ca.public_key()))
            .unwrap_or_else(|e| panic!("{certificate} is not signed by {ca}: {e}"));
    }

    /// Checks that no CA file was rewritten.
    fn assert_ca_files_untouched(dir: &Path) {
        for (name, content) in CA_FILES {
            assert_eq!(
                std::fs::read_to_string(dir.join(name)).unwrap(),
                content,
                "{name} was modified"
            );
        }
    }

    #[tokio::test]
    async fn new_host_gets_certificates_chained_to_a_legacy_ca() {
        let (service, dir) = legacy_pki();

        service.generate_host_certificate("newhost").await.unwrap();

        assert_signed_by(dir.path(), "newhost_client", "rootCA");
        assert_signed_by(dir.path(), "newhost_https", "rootCA");
        assert_signed_by(dir.path(), "newhost_server", "newhost_ca");
        assert_ca_files_untouched(dir.path());
    }

    #[tokio::test]
    async fn certificates_of_an_existing_host_are_reissued_with_a_legacy_ca() {
        let (service, dir) = legacy_pki();

        service
            .generate_host_certificate("legacyhost")
            .await
            .unwrap();

        for (name, previous) in [SERVER_CERT, HTTPS_CERT] {
            let current = std::fs::read_to_string(dir.path().join(name)).unwrap();
            assert_ne!(current, previous, "{name} was not reissued");
        }
        assert_signed_by(dir.path(), "legacyhost_server", "legacyhost_ca");
        assert_signed_by(dir.path(), "legacyhost_https", "rootCA");
        assert_ca_files_untouched(dir.path());
    }

    /// Replaces `file` with `content`, then expects the generation for a new
    /// host to fail with an error naming that file and to issue nothing.
    async fn assert_rejected(file: &str, content: &str) -> String {
        let (service, dir) = legacy_pki();
        std::fs::write(dir.path().join(file), content).unwrap();

        let error = service
            .generate_host_certificate("newhost")
            .await
            .expect_err("generation should fail");

        let message = format!("{error:#}");
        assert!(message.contains(file), "{file} is not named in: {message}");
        assert!(!dir.path().join("newhost_client.pem").exists());
        assert!(!dir.path().join("newhost_https.pem").exists());
        message
    }

    #[tokio::test]
    async fn an_unreadable_ca_key_is_named_without_its_content() {
        assert_rejected("rootCA.key", "").await;

        let corrupted =
            "-----BEGIN RSA PRIVATE KEY-----\nc2VjcmV0\n-----END RSA PRIVATE KEY-----\n";
        let message = assert_rejected("rootCA.key", corrupted).await;
        assert!(!message.contains("c2VjcmV0"), "{message}");

        let one_line = "-----BEGIN RSA PRIVATE KEY----- c2VjcmV0\n";
        let message = assert_rejected("rootCA.key", one_line).await;
        // The parser error holds the offending line as a list of bytes.
        assert!(!message.contains("99, 50, 86"), "{message}");
    }

    #[tokio::test]
    async fn an_invalid_ca_certificate_is_named() {
        assert_rejected("rootCA.pem", "invalid certificate content").await;
    }

    #[tokio::test]
    async fn a_ca_key_not_matching_its_certificate_issues_nothing() {
        assert_rejected("rootCA.key", HOST_CA_KEY.1).await;
    }
}
