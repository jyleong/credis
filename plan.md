🧠 Mental Model First
Before writing code, understand what Redis actually is:

A TCP server that accepts client connections
Parses a simple text protocol called RESP (Redis Serialization Protocol)
Executes commands against an in-memory data store
Returns results back over the same TCP connection

Your Rust project will mirror this architecture exactly.

🗺️ Project Phases
Think of this in 4 phases, each buildable and testable independently:
Phase 1 — The Foundation
Build a TCP server that accepts connections and echoes back messages. This teaches you Rust's std::net or tokio networking before any Redis logic gets in the way.
Phase 2 — The Protocol
Implement RESP parsing. This is the most intellectually interesting part — you'll write a real parser in Rust, which teaches pattern matching, enums, and error handling deeply.
Phase 3 — The Store + Commands
Build the in-memory data store (a HashMap behind a Mutex or RwLock) and implement commands one by one: PING, SET, GET, DEL, EXISTS, then EXPIRE/TTL.
Phase 4 — Concurrency + Polish
Handle multiple clients simultaneously using tokio::spawn, add TTL expiration, and optionally persistence.

+OK\r\n              → Simple String
-ERR bad cmd\r\n     → Error
:42\r\n              → Integer
$5\r\nHello\r\n      → Bulk String
*2\r\n$3\r\nGET\r\n$3\r\nfoo\r\n  → Array (a command!)