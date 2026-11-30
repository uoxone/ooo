# Toko Development Checklist

## P0 — Core
- [x] Architecture
- [x] YAML Parser
- [x] Configuration
- [x] HTTP Server
- [x] Request / Response
- [x] Router
- [x] Core tests

## P1 — Web Features
- [x] Views
- [x] Template Engine
- [x] Static Files
- [x] MIME Types
- [x] Error Handling

## P2 — Developer Tools
- [x] CLI
- [x] Project Generator (`toko create project`)
- [x] Run Command (`toko run`)
- [x] Build Command (`toko build`)
- [x] Standalone Deployment

## P3 — Quality
- [x] Unit / integration / security tests
- [x] Perf harness
- [x] Docs site (`docs/`)
- [x] Agent rules (`AGENTS.md`, `.cursor/rules/`)

## Agent gate (every PR / task)
- [ ] No new crates
- [ ] Scaffold shape preserved
- [ ] Tests added/updated + `cargo test` green
- [ ] Docs HTML + `search.json` updated
