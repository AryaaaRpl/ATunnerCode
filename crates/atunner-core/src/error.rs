use thiserror::Error;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("HTTP request error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Security validation error: {0}")]
    Security(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("OS platform error ({context}): {message}")]
    Platform { context: String, message: String },

    #[error("External tool error ({tool}): {message}")]
    ExternalTool { tool: String, message: String },

    #[error("AI advisor error: {0}")]
    Ai(String),

    #[error("Secret store error: {0}")]
    Secret(String),

    #[error("Configuration error: {0}")]
    Config(String),
}

impl AppError {
    pub fn platform(context: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Platform {
            context: context.into(),
            message: message.into(),
        }
    }

    pub fn external_tool(tool: impl Into<String>, message: impl Into<String>) -> Self {
        Self::ExternalTool {
            tool: tool.into(),
            message: message.into(),
        }
    }
}
