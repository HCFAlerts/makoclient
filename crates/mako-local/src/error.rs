use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("Download failed: {0}")]
    Network(String),
    #[error("Refused to use {0}: only https downloads from official Mojang hosts are allowed.")]
    UntrustedUrl(String),
    #[error("The downloaded {what} did not match its checksum.")]
    Checksum { what: String },
    #[error("The Mojang download list is not usable: {0}")]
    Manifest(String),
    #[error("Mojang does not offer a Java runtime for this system.")]
    UnsupportedPlatform,
    #[error("The EULA has not been accepted.")]
    EulaNotAccepted,
    #[error("{0}")]
    World(String),
    #[error("The server could not be started: {0}")]
    Server(String),
    #[error("The chosen server port was taken.")]
    PortInUse,
    #[error("Cancelled.")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;
