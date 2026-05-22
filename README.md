# credis

A Redis-compatible in-memory key-value store built from scratch in Rust, as a learning project.

## Overview

`credis` mirrors the core architecture of Redis:

1. **TCP server** — accepts client connections on `127.0.0.1:8080`
2. **RESP parser** — speaks the [Redis Serialization Protocol](https://redis.io/docs/reference/protocol-spec/) so any Redis client (e.g. `redis-cli`) can connect
3. **In-memory store** — a `HashMap`-backed store supporting strings, lists, and hash maps
4. **Persistence** — snapshots the store to `backup.db` using `bincode` every 10 seconds (and on explicit `SAVE`), reloading it on startup

Each client connection runs in its own `tokio::spawn` task, sharing a single `Arc<Mutex<CredisStore>>`.

## Architecture

```
src/
├── main.rs       — TCP listener, connection handler, command executor, snapshot scheduler
├── lib.rs        — Module declarations
├── resp.rs       — RESP protocol parser and serializer (RespValue enum)
├── store.rs      — In-memory store (CredisStore) with TTL-aware get and all data-type operations
└── commands.rs   — Command enum and parser (maps RESP arrays → typed Command variants)
```

### Data Flow

```
TCP bytes → RespValue::parse() → Command::parse() → execute() → RespValue::serialize() → TCP bytes
```

## Supported Commands

| Command | Syntax | Description |
|---|---|---|
| `PING` | `PING` | Returns `PONG` |
| `ECHO` | `ECHO <value>` | Returns the value |
| `GET` | `GET <key>` | Get a string value |
| `SET` | `SET <key> <value> [EX <seconds>]` | Set a string value with optional TTL |
| `DEL` | `DEL <key>` | Delete a key |
| `EXISTS` | `EXISTS <key>` | Returns 1 if key exists, 0 otherwise |
| `RPUSH` | `RPUSH <key> <val> [val ...]` | Append values to a list |
| `LPUSH` | `LPUSH <key> <val> [val ...]` | Prepend values to a list |
| `LRANGE` | `LRANGE <key> <start> <stop>` | Get a range of list elements |
| `HSET` | `HSET <key> <field> <value>` | Set a hash field |
| `HGET` | `HGET <key> <field>` | Get a hash field value |
| `HDEL` | `HDEL <key> <field> [field ...]` | Delete hash fields |
| `HLEN` | `HLEN <key>` | Number of fields in a hash |
| `HGETALL` | `HGETALL <key>` | All fields and values in a hash |
| `SAVE` | `SAVE` | Manually trigger a DB snapshot |

## Getting Started

**Prerequisites:** Rust toolchain (edition 2024)

```bash
# Build and run
cargo run

# Run tests
cargo test
```

The server starts on `127.0.0.1:8080`. Connect with any Redis client:

```bash
redis-cli -p 8080
```

## Persistence

- On startup, `credis` attempts to load `backup.db` from the working directory.
- A background task saves a snapshot every **10 seconds**, but only when data has changed (dirty flag).
- The `SAVE` command triggers an immediate snapshot.
- Snapshots are binary-encoded with [`bincode`](https://github.com/bincode-org/bincode).

## Dependencies

| Crate | Purpose |
|---|---|
| `tokio` | Async runtime and TCP networking |
| `serde` | Serialization derive macros |
| `bincode` | Binary serialization for DB snapshots |
| `bytes` | Efficient byte buffer handling |
| `thiserror` | Ergonomic error type definitions |
