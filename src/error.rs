use std::fmt;
use rumqttc::ClientError;

#[derive(Debug)]
pub enum ServerError {
    Io(std::io::Error),
    Mqtt(ClientError),
}

impl From<std::io::Error> for ServerError {
    fn from(err: std::io::Error) -> Self {
        ServerError::Io(err)
    }
}

impl From<ClientError> for ServerError {
    fn from(err: ClientError) -> Self {
        ServerError::Mqtt(err)
    }
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServerError::Io(e) => write!(f, "IO error: {}", e),
            ServerError::Mqtt(e) => write!(f, "MQTT error: {}", e),
        }
    }
}

impl std::error::Error for ServerError {}
