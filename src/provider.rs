use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::config::AppConfig;

const MAX_CONTEXT_MESSAGES: usize = 40;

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
struct ModelListResponse {
    data: Vec<ModelInfo>,
}

#[derive(Deserialize)]
struct ModelInfo {
    id: String,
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
        self.list_models().await.map(|_| ())
    }

    pub async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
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
        let payload: ModelListResponse = response.json().await?;
        Ok(payload.data.into_iter().map(|model| model.id).collect())
    }

    pub async fn send(&self, history: &[ChatMessage]) -> Result<String, ProviderError> {
        let mut messages = Vec::with_capacity(history.len() + 1);
        if !self.config.system_prompt.trim().is_empty() {
            messages.push(ChatMessage {
                role: "system".into(),
                content: self.config.system_prompt.clone(),
            });
        }
        let context_start = history.len().saturating_sub(MAX_CONTEXT_MESSAGES);
        messages.extend(history[context_start..].iter().cloned());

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
    use mockito::{Matcher, Server};

    #[test]
    fn chat_messages_have_expected_roles() {
        assert_eq!(ChatMessage::user("hello").role, "user");
        assert_eq!(ChatMessage::assistant("hi").role, "assistant");
    }

    #[tokio::test]
    async fn sends_openai_compatible_chat_request_without_a_key_for_local_servers() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/v1/chat/completions")
            .match_header("content-type", "application/json")
            .match_body(Matcher::Json(serde_json::json!({
                "model": "test-model",
                "messages": [
                    {
                        "role": "system",
                        "content": "You are APEX AI, a helpful and accurate assistant."
                    },
                    {"role": "user", "content": "hello"}
                ]
            })))
            .with_status(200)
            .with_body(r#"{"choices":[{"message":{"role":"assistant","content":"Hello from the test server."}}]}"#)
            .create_async()
            .await;

        let mut config = AppConfig::default();
        config.api_base_url = format!("{}/v1", server.url());
        config.model = "test-model".into();
        config.api_key_env.clear();
        let client = AiClient::new(config).unwrap();

        let answer = client.send(&[ChatMessage::user("hello")]).await.unwrap();
        assert_eq!(answer, "Hello from the test server.");
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn limits_chat_context_to_the_most_recent_messages() {
        let mut server = Server::new_async().await;
        let mut expected = vec![serde_json::json!({
            "role": "system",
            "content": "You are APEX AI, a helpful and accurate assistant."
        })];
        expected.extend((10..50).map(|index| serde_json::json!({
            "role": if index % 2 == 0 { "user" } else { "assistant" },
            "content": format!("message-{index}")
        })));
        let mock = server
            .mock("POST", "/v1/chat/completions")
            .match_body(Matcher::Json(serde_json::json!({
                "model": "test-model",
                "messages": expected
            })))
            .with_status(200)
            .with_body(r#"{"choices":[{"message":{"role":"assistant","content":"ok"}}]}"#)
            .create_async()
            .await;

        let mut config = AppConfig::default();
        config.api_base_url = format!("{}/v1", server.url());
        config.model = "test-model".into();
        config.api_key_env.clear();
        let client = AiClient::new(config).unwrap();
        let history = (0..50)
            .map(|index| if index % 2 == 0 {
                ChatMessage::user(format!("message-{index}"))
            } else {
                ChatMessage::assistant(format!("message-{index}"))
            })
            .collect::<Vec<_>>();

        assert_eq!(client.send(&history).await.unwrap(), "ok");
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn lists_models_exposed_by_the_local_server() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/models")
            .with_status(200)
            .with_body(r#"{"data":[{"id":"qwen2.5:3b"},{"id":"llama3.2:3b"}]}"#)
            .create_async()
            .await;

        let mut config = AppConfig::default();
        config.api_base_url = format!("{}/v1", server.url());
        config.api_key_env.clear();
        let client = AiClient::new(config).unwrap();

        let models = client.list_models().await.unwrap();
        assert_eq!(models, vec!["qwen2.5:3b", "llama3.2:3b"]);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn reports_provider_http_errors_with_the_status_code() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/v1/chat/completions")
            .with_status(503)
            .with_body("temporarily unavailable")
            .create_async()
            .await;

        let mut config = AppConfig::default();
        config.api_base_url = format!("{}/v1", server.url());
        config.api_key_env.clear();
        let client = AiClient::new(config).unwrap();

        let error = client.send(&[ChatMessage::user("hello")]).await.unwrap_err();
        assert!(matches!(
            error,
            ProviderError::Http { status: StatusCode::SERVICE_UNAVAILABLE, .. }
        ));
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn rejects_successful_responses_without_an_assistant_message() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/v1/chat/completions")
            .with_status(200)
            .with_body(r#"{"choices":[]}"#)
            .create_async()
            .await;

        let mut config = AppConfig::default();
        config.api_base_url = format!("{}/v1", server.url());
        config.api_key_env.clear();
        let client = AiClient::new(config).unwrap();

        let error = client.send(&[ChatMessage::user("hello")]).await.unwrap_err();
        assert!(matches!(error, ProviderError::EmptyResponse));
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn checks_provider_availability() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("GET", "/v1/models")
            .with_status(200)
            .with_body(r#"{"data":[]}"#)
            .create_async()
            .await;

        let mut config = AppConfig::default();
        config.api_base_url = format!("{}/v1", server.url());
        config.api_key_env.clear();
        let client = AiClient::new(config).unwrap();

        client.check_connection().await.unwrap();
        mock.assert_async().await;
    }
}
