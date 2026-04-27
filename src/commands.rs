use std::time::Duration;


// Enums of commands with named fields
#[derive(Debug, PartialEq)]
pub enum Command {
    Ping,
    Echo { value: String },
    Exists {
        key: String,
    },
    Get { key: String },
    Set {
        key: String,
        value: String,
        expiry: Option<Duration>,
    },
    Del {
        key: String,
    },
    RPush {
        key: String,
        values: Vec<String>,
    },
    LPush {
        key: String,
        values: Vec<String>,
    },
    LRange {
        key: String,
        start: i64,
        stop: i64,
    },
    HSet {
        key: String,
        field: String,
        value: String,
    },
    HGet {
        key: String,
        field: String,
    },
    HDel {
        key: String,
        fields: Vec<String>,
    },
    HLen {
        key: String,
    },
    HGetAll {
        key: String,
    },
    Save,
}

#[derive(Debug)]
pub enum CommandParseError {
    InvalidCommand(String),
    WrongType(String),
    WrongNumberOfArgs,
    InvalidArgument(String),
}

impl Command {
    pub fn parse(parts: Vec<&str>) -> Result<Command, CommandParseError> {
        match parts[..] {
            ["PING" | "ping"] => Ok(Command::Ping),
            ["ECHO" | "echo", value] => Ok(Command::Echo { value: value.to_string() }),
            ["EXISTS" | "exists", key] => Ok(Command::Exists { key: key.to_string() }),
            ["GET" | "get", key] => Ok(Command::Get { key: key.to_string() }),
            ["SET" | "set", key, value, "EX" | "ex", seconds] => {
                let seconds = seconds.parse::<u64>().map_err(|_| {
                    CommandParseError::InvalidArgument(
                        "Expiry time must be a positive integer.".to_string(),
                    )
                })?;

                Ok(Command::Set {
                    key: key.to_string(),
                    value: value.to_string(),
                    expiry: Some(Duration::from_secs(seconds)),
                })
            }
            ["SET" | "set", key, value] => Ok(Command::Set {
                key: key.to_string(),
                value: value.to_string(),
                expiry: None,
            }),
            ["DEL" | "del", key] => Ok(Command::Del { key: key.to_string() }),
            ["RPUSH" | "rpush", key, ..] if parts.len() > 2 => Ok(Command::RPush {
                key: key.to_string(),
                values: parts[2..].iter().map(|v| v.to_string()).collect(),
            }),
            ["LPUSH" | "lpush", key, ..] if parts.len() > 2 => Ok(Command::LPush {
                key: key.to_string(),
                values: parts[2..].iter().map(|v| v.to_string()).collect(),
            }),
            ["LRANGE" | "lrange", key, start, stop] => {
                let start = start.parse::<i64>().map_err(|_| {
                    CommandParseError::InvalidArgument("Start index must be an integer.".to_string())
                })?;
                let stop = stop.parse::<i64>().map_err(|_| {
                    CommandParseError::InvalidArgument("Stop index must be an integer.".to_string())
                })?;
                Ok(Command::LRange {
                    key: key.to_string(),
                    start,
                    stop,
                })
            }
            ["HSET" | "hset", key, field, value] => Ok(Command::HSet {
                key: key.to_string(),
                field: field.to_string(),
                value: value.to_string(),
            }),
            ["HGET" | "hget", key, field] => Ok(Command::HGet {
                key: key.to_string(),
                field: field.to_string(),
            }),
            ["HDEL" | "hdel", key, ..] if parts.len() > 2 => Ok(Command::HDel {
                key: key.to_string(),
                fields: parts[2..].iter().map(|f| f.to_string()).collect(),
            }),
            ["HLEN" | "hlen", key] => Ok(Command::HLen { key: key.to_string() }),
            ["HGETALL" | "hgetall", key] => Ok(Command::HGetAll { key: key.to_string() }),
            ["SAVE" | "save"] => Ok(Command::Save),
            [] => Err(CommandParseError::InvalidCommand("Empty command".to_string())),
            _ => Err(CommandParseError::InvalidCommand(format!(
                "Unknown command or wrong number of arguments: {:?}",
                parts
            ))),
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_parse_ping() {
        let input = vec!["PING"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::Ping);
    }

    #[test]
    fn test_parse_echo() {
        let input = vec!["ECHO", "Hello, World!"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::Echo { value: "Hello, World!".to_string()});
    }

    #[test]
    fn test_parse_exists() {
        let input = vec!["EXISTS", "mykey"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::Exists { key: "mykey".to_string() });
    }

    #[test]
    fn test_parse_get() {
        let input = vec!["GET", "mykey"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::Get { key: "mykey".to_string() });
    }

    #[test]
    fn test_parse_set_with_expiry() {
        let input = vec!["SET", "mykey", "myvalue", "EX", "60"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::Set {
            key: "mykey".to_string(),
            value: "myvalue".to_string(),
            expiry: Some(Duration::from_secs(60)),
        }); 
    }

    #[test]
    fn test_parse_set_no_expiry() {
        let input = vec!["SET", "mykey", "myvalue"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::Set {
            key: "mykey".to_string(),
            value: "myvalue".to_string(),
            expiry: None,
        });
    }

    #[test]
    fn test_parse_del() {
        let input = vec!["DEL", "mykey"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::Del { key: "mykey".to_string() });
    }

    #[test]
    fn test_parse_rpush() {
        let input = vec!["RPUSH", "mylist", "val1", "val2"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::RPush {
            key: "mylist".to_string(),
            values: vec!["val1".to_string(), "val2".to_string()],
        });
    }

    #[test]
    fn test_parse_lpush() {
        let input = vec!["LPUSH", "mylist", "val1", "val2"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::LPush {
            key: "mylist".to_string(),
            values: vec!["val1".to_string(), "val2".to_string()],
        });
    }

    #[test]
    fn test_parse_lrange() {
        let input = vec!["LRANGE", "mylist", "0", "-1"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::LRange { key: "mylist".to_string(), start: 0, stop: -1 });
    }

    #[test]
    fn test_parse_hset() {
        let input = vec!["HSET", "myhash", "field1", "value1"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::HSet {
            key: "myhash".to_string(),
            field: "field1".to_string(),
            value: "value1".to_string(),
        });
    }

    #[test]
    fn test_parse_hget() {
        let input = vec!["HGET", "myhash", "field1"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::HGet { key: "myhash".to_string(), field: "field1".to_string() });
    }

    #[test]
    fn test_parse_hdel() {
        let input = vec!["HDEL", "myhash", "field1", "field2"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::HDel {
            key: "myhash".to_string(),
            fields: vec!["field1".to_string(), "field2".to_string()],
        });
    }

    #[test]
    fn test_parse_hlen() {
        let input = vec!["HLEN", "myhash"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::HLen { key: "myhash".to_string() });
    }

    #[test]
    fn test_parse_hgetall() {
        let input = vec!["HGETALL", "myhash"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::HGetAll { key: "myhash".to_string() });
    }

    #[test]
    fn test_parse_save() {
        let input = vec!["SAVE"];
        let command = Command::parse(input).unwrap();
        assert_eq!(command, Command::Save);
    }
}