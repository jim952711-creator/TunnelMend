//! Check the configured host and leaf certificate fingerprint. Validate
//! its lifetime and always use rustls to verify the TLS handshake signatures.
use crate::config::Config;
use ring::digest::{SHA256, digest};
use rustls::{
    ClientConfig, DigitallySignedStruct, Error, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto,
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use std::sync::Arc;
use windows_sys::Win32::Security::Cryptography::{
    CertCreateCertificateContext, CertFreeCertificateContext, CertVerifyTimeValidity,
    X509_ASN_ENCODING,
};

pub fn client(config: &Config) -> ClientConfig {
    ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Gateway {
            host: config.host.clone(),
            fingerprint: config.trusted_cert.clone(),
        }))
        .with_no_client_auth()
}

#[derive(Debug)]
struct Gateway {
    host: String,
    fingerprint: String,
}

fn algorithms() -> crypto::WebPkiSupportedAlgorithms {
    crypto::ring::default_provider().signature_verification_algorithms
}

impl ServerCertVerifier for Gateway {
    fn verify_server_cert(
        &self,
        cert: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let fingerprint: String = digest(&SHA256, cert.as_ref())
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if !name.to_str().eq_ignore_ascii_case(&self.host) || fingerprint != self.fingerprint {
            return Err(Error::General(
                "Gateway certificate fingerprint mismatch".into(),
            ));
        }
        // SAFETY: cert lives through the constructor, the returned context
        // owns its CERT_INFO and is released immediately after the time check.
        let validity = unsafe {
            let ctx =
                CertCreateCertificateContext(X509_ASN_ENCODING, cert.as_ptr(), cert.len() as u32);
            if ctx.is_null() {
                return Err(Error::General("InvalidCertificate".into()));
            }
            let value = CertVerifyTimeValidity(std::ptr::null(), (*ctx).pCertInfo);
            CertFreeCertificateContext(ctx);
            value
        };
        if validity != 0 {
            return Err(Error::General(
                if validity < 0 {
                    "certificate is not yet valid"
                } else {
                    "certificate has expired"
                }
                .into(),
            ));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        crypto::verify_tls12_signature(msg, cert, dss, &algorithms())
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        crypto::verify_tls13_signature(msg, cert, dss, &algorithms())
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        algorithms().supported_schemes()
    }
}
