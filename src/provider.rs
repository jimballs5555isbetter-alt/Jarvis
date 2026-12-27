use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::config::AppConfig;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn user(content: impl Into<String>) -> Self {
        Self { role: "user".into(), content: content.into() }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self { role: "assistant".into(), content: content.into() }
    }
}

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("Invalid provider configuration: {0}")]
    InvalidConfig(&'static str),
    #[error("Could not reach the AI provider: {0}")]
    Network(#[from] reqwest::Error),
    #[error("The AI provider returned HTTP {status}: {message}")]
    Http { status: StatusCode, message: String },
    #[error("The provider response did not contain an assistant message")]
    EmptyResponse,
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMessage>,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ChatMessage,
}

pub struct AiClient {
    http: Client,
    config: AppConfig,
}

impl AiClient {
    pub fn new(config: AppConfig) -> Result<Self, ProviderError> {
        config.validate().map_err(ProviderError::InvalidConfig)?;
        let http = Client::builder()
            .timeout(std::time::Duration::from_secs(config.request_timeout_seconds))
            .user_agent(concat!("APEX-AI/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { http, config })
    }

    pub async fn check_connection(&self) -> Result<(), ProviderError> {
        let base = self.config.api_base_url.trim_end_matches('/');
        let endpoint = format!("{base}/models");
        let mut request = self.http.get(endpoint);
        if let Some(key) = self.config.api_key() {
            request = request.bearer_auth(key);
        }
        let response = request.send().await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            let message = body.chars().take(500).collect::<String>();
            return Err(ProviderError::Http { status, message });
        }
        Ok(())
    }

    pub async fn send(&self, history: &[ChatMessage]) -> Result<String, ProviderError> {
        let mut messages = Vec::with_capacity(history.len() + 1);
        if !self.config.system_prompt.trim().is_empty() {
            messages.push(ChatMessage {
                role: "system".into(),
                content: self.config.system_prompt.clone(),
            });
        }
        messages.extend(history.iter().cloned());

        let base = self.config.api_base_url.trim_end_matches('/');
        let endpoint = format!("{base}/chat/completions");
        let mut request = self.http
            .post(endpoint)
            .json(&ChatRequest { model: &self.config.model, messages });
        if let Some(key) = self.config.api_key() {
            request = request.bearer_auth(key);
        }
        let response = request.send().await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            // Avoid dumping response bodies that could contain provider diagnostics or secrets.
            let message = body.chars().take(500).collect::<String>();
            return Err(ProviderError::Http { status, message });
        }

        let payload: ChatResponse = response.json().await?;
        let answer = payload.choices.into_iter().next()
            .map(|choice| choice.message.content.trim().to_owned())
            .filter(|content| !content.is_empty())
            .ok_or(ProviderError::EmptyResponse)?;
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_messages_have_expected_roles() {
        assert_eq!(ChatMessage::user("hello").role, "user");
        assert_eq!(ChatMessage::assistant("hi").role, "assistant");
    }
}
