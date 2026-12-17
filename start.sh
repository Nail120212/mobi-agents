#!/bin/sh
# Starts the built-in model, builds the sandbox, then runs Mobi Agents.
set -e
: "${MOBI_TOKEN:?Set MOBI_TOKEN to a secret of 8+ characters}"
docker start mobi-ollama 2>/dev/null || docker run -d --name mobi-ollama --restart unless-stopped \
  -p 127.0.0.1:11434:11434 -e OLLAMA_CONTEXT_LENGTH=16384 -v mobi-models:/root/.ollama ollama/ollama
until docker exec mobi-ollama ollama list >/dev/null 2>&1; do sleep 1; done
docker exec mobi-ollama ollama pull nemotron-3-nano:4b
docker build -t mobi-sandbox sandbox
# Claude Code and Codex can only reach their AI providers, through this proxy.
docker network inspect mobi-net >/dev/null 2>&1 || docker network create --internal mobi-net
docker rm -f mobi-proxy >/dev/null 2>&1 || true
docker run -d --name mobi-proxy --restart unless-stopped -v "$PWD/sandbox/squid.conf:/etc/squid/squid.conf:ro" ubuntu/squid
docker network connect mobi-net mobi-proxy
exec cargo run --release
