# Bricks

**Self-hosted AI teammates with their own computers.**

Bricks is a Rust reference implementation of the mechanics behind
[Grok Bot](https://grok.com/product/bot): specialist bots that work in chat,
each with an isolated computer workspace, tools, memory, routines, approval
gates, and bot-to-bot delegation.

> This is an independent, local-first project. It is not affiliated with xAI /
> SpaceXSI and does not contain proprietary Grok code.

## Why this exists

The [research dossier](RESEARCH.md) captures the public evidence for how Grok Bot
works — an agent with a computer, chat teammates, routines, multi-bot chains,
reviewable memory, and policy-gated actions. Bricks turns those mechanics into a
small, inspectable Rust system you can run on your own machine.

## Status

Milestones are committed individually:

- [x] **M1** — Research dossier + Rust scaffold
- [x] **M2** — Chat workspace, bots, persistent store
- [x] **M3** — Agent runtime, per-bot computers, policy + approvals, delegation, providers
- [ ] **M4** — Routines, workflows, reviewable memory
- [ ] **M5** — Web UI and guided demo
- [ ] **M6** — Documentation, container, final polish

## Quickstart

```bash
# placeholder until M6
cargo run -- serve
```

## Documentation

- [RESEARCH.md](RESEARCH.md) — evidence from official Grok Bot pages
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — design and trade-offs (M6)

## License

MIT
