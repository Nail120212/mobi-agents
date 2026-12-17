# Mobi Agents

![Mobi Agents](assets/banner.svg)

Open-source, phone-first front end for coding agents. Rust server, web UI, Android app.

## Quick start (built-in model, no API key)
    MOBI_TOKEN=choose-a-long-secret ./start.sh

The first run downloads Nemotron 3 Nano 4B. Enter the token in Settings and start chatting.

## Sandbox (needs Docker)
    docker build -t mobi-sandbox sandbox
    docker run -it --rm -v mobi-home:/home/node mobi-sandbox claude
    docker run -it --rm -v mobi-home:/home/node mobi-sandbox codex login --device-auth

The last two sign in once. Files go in the `mobi-work` volume, or set `MOBI_DIR` to an absolute project path (writable by user id 1000).

- Every container: read-only system, no capabilities, non-root, CPU, memory, process and time limits.
- Optional stronger isolation: install gVisor and set `MOBI_RUNTIME=runsc`.
- Run `./start.sh` once before signing in; it creates the proxy network.
- Open-model commands run with no network and no logins.
- Claude Code and Codex reach only AI provider domains. They can still read their own saved login.

## Run
    MOBI_TOKEN=choose-a-long-secret cargo run --release

Open http://127.0.0.1:7777. In Settings, enter the token and, for API providers, a key and model ID.

- To reach it from a phone, set `MOBI_ADDR=0.0.0.0:7777`. Plain HTTP exposes the token and keys on the network, so use Tailscale or an HTTPS proxy outside a trusted LAN.
- "localhost" for Ollama means the server computer.
- Anthropic API: use Custom API with URL `https://api.anthropic.com/v1`.

## Android
Open this project folder in Android Studio or AndroidIDE and run `sh gradlew assembleDebug`. Enter your server address.
The agent runs on your computer; the app is a remote control for it.

## Roadmap
1. Approve file edits as swipeable diffs.
2. Notification when a long task finishes.
3. Voice input, chat history, QR-code pairing.
