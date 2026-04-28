
use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncReadExt, BufReader, AsyncWriteExt};
use tokio::sync::Mutex;
use credis::resp::RespValue;
use credis::commands::Command;
use credis::store::{CredisStore, CredisValue};
use std::sync::Arc;

// Type alias for shared database
type SharedDB = Arc<Mutex<CredisStore>>;
const DB_PATH: &str = "backup.db";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db: SharedDB = Arc::new(Mutex::new(CredisStore::new()));
    let listener = TcpListener::bind("127.0.0.1:8080").await.unwrap();
    loop {
        let (socket, addr) = listener.accept().await?;
        println!("New connection from {}", addr);
        let db = Arc::clone(&db);
        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket, db).await {
                eprintln!("Error processing connection from {}: {}", addr, e);
            }
        });
    }
}

async fn handle_connection(mut socket: TcpStream, db: SharedDB) -> std::io::Result<()> {
    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);
    let mut buf = [0u8; 1024];

    loop {

        // analyze this:
        let n = reader.read(&mut buf).await?;
        if n == 0 { return Ok(()); } // client disconnected

        let input = match std::str::from_utf8(&buf[..n]) {
            Ok(s) => s,
            Err(_) => {
                writer.write_all(b"-ERR invalid UTF-8\r\n").await?;
                continue;
            }
        };

        let resp_value = match RespValue::parse(input) {
            Ok(v) => v,
            Err(_) => {
                writer.write_all(b"-ERR parse error\r\n").await?;
                continue;
            }
        };


        // 2. Extract the array of bulk strings (all Redis commands are arrays)
        let parts: Vec<&str> = match &resp_value {
            RespValue::Array(Some(items)) => items
                .iter()
                .filter_map(|v| match v {
                    RespValue::BulkString(Some(s)) => Some(s.as_str()),
                    _ => None,
                })
                .collect(),
            _ => {
                writer.write_all(b"-ERR expected array\r\n").await?;
                continue;
            }
        };

        // 3. Parse into a Command
        let command = match Command::parse(parts) {
            Ok(cmd) => cmd,
            Err(e) => {
                let msg = format!("-ERR {:?}\r\n", e);
                writer.write_all(msg.as_bytes()).await?;
                continue;
            }
        };

        // execute
        let response = execute(command, &db).await;
        writer.write_all(response.serialize().as_bytes()).await?
    }
}

async fn execute(command: Command, db: &SharedDB) -> RespValue {
    let mut db_lock = db.lock().await;
    match command {
        Command::Ping => RespValue::SimpleString("PONG".to_string()),

        Command::Echo { value } => RespValue::BulkString(Some(value)),

        Command::Set { key, value, expiry } => {
            let ttl_secs = expiry.map(|d| d.as_secs());
            db_lock.set(key, CredisValue::String(value), ttl_secs);
            RespValue::SimpleString("OK".to_string())
        }

        Command::Get { key } => match db_lock.get(&key) {
            Some(entry) => match &entry.value {
                CredisValue::String(s) => RespValue::BulkString(Some(s.clone())),
                _ => RespValue::Error(
                    "WRONGTYPE Operation against a key holding the wrong kind of value".to_string(),
                ),
            },
            None => RespValue::BulkString(None),
        },

        Command::Exists { key } => {
            let count = db_lock.exists(&[key]);
            RespValue::Integer(count as i64)
        }

        Command::Del { key } => {
            let count = db_lock.del(&[key]);
            RespValue::Integer(count as i64)
        }

        Command::RPush { key, values } => match db_lock.rpush(&key, values) {
            Ok(len) => RespValue::Integer(len as i64),
            Err(e) => RespValue::Error(e.to_string()),
        },

        Command::LPush { key, values } => match db_lock.lpush(&key, values) {
            Ok(len) => RespValue::Integer(len as i64),
            Err(e) => RespValue::Error(e.to_string()),
        },

        Command::LRange { key, start, stop } => match db_lock.lrange(&key, start, stop) {
            Ok(items) => RespValue::Array(Some(
                items.into_iter().map(|s| RespValue::BulkString(Some(s))).collect(),
            )),
            Err(e) => RespValue::Error(e.to_string()),
        },

        Command::HSet { key, field, value } => match db_lock.hset(&key, &field, value) {
            Ok(is_new) => RespValue::Integer(if is_new { 1 } else { 0 }),
            Err(e) => RespValue::Error(e.to_string()),
        },

        Command::HGet { key, field } => match db_lock.hget(&key, &field) {
            Ok(Some(v)) => RespValue::BulkString(Some(v.clone())),
            Ok(None) => RespValue::BulkString(None),
            Err(e) => RespValue::Error(e.to_string()),
        },

        Command::HDel { key, fields } => match db_lock.hdel(&key, fields) {
            Ok(count) => RespValue::Integer(count as i64),
            Err(e) => RespValue::Error(e.to_string()),
        },

        Command::HLen { key } => match db_lock.hlen(&key) {
            Ok(len) => RespValue::Integer(len as i64),
            Err(e) => RespValue::Error(e.to_string()),
        },

        Command::HGetAll { key } => match db_lock.hgetall(&key) {
            Ok(Some(map)) => {
                let mut items = Vec::with_capacity(map.len() * 2);
                for (k, v) in map {
                    items.push(RespValue::BulkString(Some(k.clone())));
                    items.push(RespValue::BulkString(Some(v.clone())));
                }
                RespValue::Array(Some(items))
            }
            Ok(None) => RespValue::Array(Some(vec![])),
            Err(e) => RespValue::Error(e.to_string()),
        },

        Command::Save => RespValue::SimpleString("OK".to_string()),
    }
}