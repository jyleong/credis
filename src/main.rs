// what you will learn:
// - tokio::net:;TcpListener
// async/await fundamentals
// tokio spawn for concurrent connections

use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncReadExt, BufReader, AsyncBufReadExt, AsyncWriteExt};
use credis::resp::RespValue;
use credis::commands::{Command, CommandParseError};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:8080").await.unwrap();
    loop {
        let (socket, addr) = listener.accept().await?;
        println!("New connection from {}", addr);
        tokio::spawn(async move {
            if let Err(e) = handle_connection(socket).await {
                eprintln!("Error processing connection from {}: {}", addr, e);
            }
        });
    }
}

async fn handle_connection(mut socket: TcpStream) -> std::io::Result<()> {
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
        let response = execute(command);
        writer.write_all(response.serialize().as_bytes()).await?;
    }
}

fn execute(command: Command) -> RespValue {
    match command {
        Command::Ping => RespValue::SimpleString("PONG".to_string()),
        _ => RespValue::Error("ERR not yet implemented".to_string()),
    }
}