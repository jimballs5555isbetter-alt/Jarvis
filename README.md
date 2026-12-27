# APEX AI

A native Rust + GTK4 desktop AI assistant for Bazzite Linux.

## Project goals

- Dark, red-accented desktop interface
- Cloud-connected AI chat (provider/model configurable)
- Local conversation history and memory
- Voice input and spoken responses
- Extensible assistant tools, with explicit user permission

## Development

Requirements: Rust toolchain, GTK4 development libraries, and a working GTK4 runtime.

```bash
cargo run
```

## Status

Early development. The first milestone is the native chat GUI; AI provider integration and persistent memory will follow.

## Privacy

API credentials should be stored locally and never committed to this repository. Do not put secrets in source files or issue reports.
