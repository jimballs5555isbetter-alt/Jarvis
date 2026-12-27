# APEX AI

A native Rust + GTK4 desktop AI assistant, developed for Bazzite Linux.

## Current capabilities

- Native GTK4 desktop interface (work in progress)
- OpenAI-compatible chat-completions client
- Configurable API base URL and model
- API keys read from an environment variable; secrets are never stored in the repository or settings file
- Local JSON conversation-storage foundation
- Unit tests and GitHub Actions Linux build checks

## Development

Requirements: Rust stable, GTK4 development libraries, and a GTK4 runtime.

```bash
cargo fmt --all -- --check
cargo test --all-targets
cargo check --all-targets
cargo run
```

## Provider configuration

The default API base URL is `https://api.openai.com/v1`, the default model is `gpt-4o-mini`, and the API key environment variable is `APEX_AI_API_KEY`. The provider client supports services that implement the OpenAI-compatible `/chat/completions` endpoint.

Set the key in your local shell before launching the app:

```bash
export APEX_AI_API_KEY="your-key"
```

Do not commit API keys, tokens, or private configuration to GitHub. The GUI settings flow for editing provider/model configuration and the chat UI integration are still in development.

## Data locations

- Settings: `$XDG_CONFIG_HOME/apex-ai/config.json` (or the platform config directory)
- Conversation history: `$XDG_DATA_HOME/apex-ai/conversations.json` (or the platform data directory)

Conversation history is local to the user account. It is not synchronized to a cloud service.

## Status

The project is not yet release-ready. CI checks are being added incrementally; passing CI is necessary but does not by itself prove the complete GUI works on every system.
