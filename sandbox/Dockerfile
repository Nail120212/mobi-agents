FROM node:22-bookworm
RUN apt-get update && apt-get install -y ripgrep python3 && rm -rf /var/lib/apt/lists/*
RUN npm install -g @anthropic-ai/claude-code @openai/codex
RUN mkdir /work && chown node:node /work
USER node
WORKDIR /work
