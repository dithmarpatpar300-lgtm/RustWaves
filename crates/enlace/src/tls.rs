//! Cómo se comprueba el certificado de la otra punta.
//!
//! No hay autoridades: cada equipo tiene su certificado propio. En los dos
//! lados se comprueba la firma del apretón de manos (la otra punta tiene la
//! clave de ese certificado). Además, el cliente exige la huella de su PC; la
//! PC decide después, con el saludo, si ese certificado está autorizado.

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, ring, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{CertificateError, DigitallySignedStruct, DistinguishedName, SignatureScheme};

use crate::identidad::Huella;

/// `ring` no trae intercambio de claves poscuántico y por eso rustls lo marca
/// como obsoleto. Se usa porque no exige CMake; el enlace es solo de red local.
#[expect(deprecated)]
pub(crate) fn proveedor() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

macro_rules! comprobar_firmas {
    () => {
        fn verify_tls12_signature(
            &self,
            mensaje: &[u8],
            certificado: &CertificateDer<'_>,
            firma: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, rustls::Error> {
            let p = proveedor();
            verify_tls12_signature(mensaje, certificado, firma, &p.signature_verification_algorithms)
        }

        fn verify_tls13_signature(
            &self,
            mensaje: &[u8],
            certificado: &CertificateDer<'_>,
            firma: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, rustls::Error> {
            let p = proveedor();
            verify_tls13_signature(mensaje, certificado, firma, &p.signature_verification_algorithms)
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            proveedor().signature_verification_algorithms.supported_schemes()
        }
    };
}

/// Del lado del celular: solo vale el certificado con la huella de su PC.
#[derive(Debug)]
pub(crate) struct SoloEstaPc(pub Huella);

impl ServerCertVerifier for SoloEstaPc {
    fn verify_server_cert(
        &self,
        certificado: &CertificateDer<'_>,
        _intermedios: &[CertificateDer<'_>],
        _nombre: &ServerName<'_>,
        _ocsp: &[u8],
        _ahora: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if Huella::de(certificado) == self.0 {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure))
        }
    }

    comprobar_firmas!();
}

/// Del lado de la PC: exige certificado y prueba de su clave; no autoriza todavía.
#[derive(Debug)]
pub(crate) struct CualquierEquipo;

impl ClientCertVerifier for CualquierEquipo {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        _certificado: &CertificateDer<'_>,
        _intermedios: &[CertificateDer<'_>],
        _ahora: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        Ok(ClientCertVerified::assertion())
    }

    comprobar_firmas!();
}
