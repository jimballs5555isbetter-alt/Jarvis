# APEX AI

A native Rust + GTK4 desktop AI assistant, developed for Bazzite Linux.

## Current capabilities

- Native GTK4 desktop interface (work in progress)
- Local-first chat through an Ollama-compatible API endpoint
- Configurable API base URL and model
- Discover and select locally available models from the settings window
- Optional API-key environment variable for compatible hosted providers
- Local JSON conversation history with restore and recent-conversation switching
- Bounded model context so long conversations do not send unlimited history
- Unit tests and GitHub Actions Linux build checks

## Local AI defaults

APEX AI is designed to work locally by default. It expects an Ollama-compatible server at `http://127.0.0.1:11434/v1` and uses `qwen2.5:3b` as the default model. Local requests do not require an API key. The model must be available in the local model runtime before chat can work.

Provider settings are stored at `~/.config/apex-ai/config.json` (or the platform config directory). Example:

```json
{
  "api_base_url": "http://127.0.0.1:11434/v1",
  "model": "qwen2.5:3b",
  "api_key_env": "APEX_AI_API_KEY",
  "system_prompt": "You are APEX AI, a helpful and accurate assistant.",
  "request_timeout_seconds": 90
}
```

For an optional hosted OpenAI-compatible provider, set `APEX_AI_API_KEY` in the local shell and change the API base URL and model in the config file. Never commit API keys or tokens.

## Development

Requirements: Rust stable, GTK4 development libraries, and a GTK4 runtime.

```bash
cargo fmt --all -- --check
cargo test --all-targets
cargo check --all-targets
cargo run
```

## Data locations

- Settings: `$XDG_CONFIG_HOME/apex-ai/config.json` (or the platform config directory)
- Conversation history: `$XDG_DATA_HOME/apex-ai/conversations.json` (or the platform data directory)

Conversation history is local to the user account. It is not synchronized to a cloud service.

## Status

The project is not yet release-ready. The GUI-to-provider chat path, editable connection settings, local history, model discovery, and startup connectivity check are implemented. Automated checks cover formatting, unit tests, Linux builds, and optimized release builds on Ubuntu 24.04 and Fedora 43. A headless GTK startup smoke test currently runs on Ubuntu 24.04; Fedora GUI startup testing is still pending. Remaining work includes broader interactive GUI testing, provider compatibility checks, runtime setup guidance, and desktop packaging. No installation steps should be attempted until those checks are complete.
