use std::fmt;

/// Errors produced by the Ollama Desktop core library.
#[derive(Debug)]
pub enum CoreError {
    /// The Ollama HTTP endpoint could not be reached.
    Connection { host: String, detail: String },
    /// Ollama responded with a non-success HTTP status.
    Api { status: u16, body: String },
    /// The response body could not be decoded.
    Decode(String),
    /// A streaming response failed mid-way.
    Stream(String),
    /// Operating system error.
    Io(std::io::Error),
    /// Invalid user input.
    InvalidInput(String),
}

impl CoreError {
    /// Stable, machine-readable error code used by CLI JSON output and MCP results.
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::Connection { .. } => "connection",
            CoreError::Api { .. } => "api_error",
            CoreError::Decode(_) => "decode",
            CoreError::Stream(_) => "stream",
            CoreError::Io(_) => "io",
            CoreError::InvalidInput(_) => "invalid_input",
        }
    }

    /// Exit code used by the CLI for this error class.
    pub fn exit_code(&self) -> i32 {
        match self {
            CoreError::Connection { .. } => 3,
            _ => 1,
        }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Connection { host, detail } => {
                write!(f, "cannot reach Ollama at {host}: {detail}")
            }
            CoreError::Api { status, body } => write!(f, "Ollama returned HTTP {status}: {body}"),
            CoreError::Decode(d) => write!(f, "invalid response from Ollama: {d}"),
            CoreError::Stream(d) => write!(f, "stream interrupted: {d}"),
            CoreError::Io(e) => write!(f, "io error: {e}"),
            CoreError::InvalidInput(d) => write!(f, "invalid input: {d}"),
        }
    }
}

impl std::error::Error for CoreError {}

impl From<std::io::Error> for CoreError {
    fn from(value: std::io::Error) -> Self {
        CoreError::Io(value)
    }
}
