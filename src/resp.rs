#[derive(Debug, PartialEq)]
pub enum RespValue {
    SimpleString(String),
    Error(String),
    Integer(i64),
    BulkString(Option<String>),
    Array(Option<Vec<RespValue>>),
}

#[derive(Debug, PartialEq)]
pub enum RespValueParseError {
    InvalidInteger,
    InvalidBulkStringLength,
    UnexpectedEndOfInput,
    InvalidArrayLength,
    InvalidRespType,
}

// TCP bytes → RESP parser → RespValue::Array(["GET", "foo"]) → Command::parse → Command::Get { key: "foo" }

impl RespValue {
    pub fn parse(input: &str) -> Result<RespValue, RespValueParseError> {
        let mut lines = input.split("\r\n");
        Self::parse_from_lines(&mut lines)
    }

    fn parse_from_lines<'a>(
        lines: &mut impl Iterator<Item = &'a str>,
    ) -> Result<RespValue, RespValueParseError> {
        let line = lines.next().ok_or(RespValueParseError::UnexpectedEndOfInput)?;

        match line.chars().next() {
            Some('+') => Ok(RespValue::SimpleString(line[1..].to_string())),
            Some('-') => Ok(RespValue::Error(line[1..].to_string())),
            Some(':') => {
                let n = line[1..].parse::<i64>()
                    .map_err(|_| RespValueParseError::InvalidInteger)?;
                Ok(RespValue::Integer(n))
            }
            Some('$') => {
                if &line[1..] == "-1" {
                    return Ok(RespValue::BulkString(None));
                }
                let _len = line[1..].parse::<usize>()
                    .map_err(|_| RespValueParseError::InvalidBulkStringLength)?;
                let data = lines.next().ok_or(RespValueParseError::UnexpectedEndOfInput)?;
                Ok(RespValue::BulkString(Some(data.to_string())))
            }
            Some('*') => {
                if &line[1..] == "-1" {
                    return Ok(RespValue::Array(None));
                }
                let count = line[1..].parse::<usize>()
                    .map_err(|_| RespValueParseError::InvalidArrayLength)?;
                let mut items = Vec::with_capacity(count);
                for _ in 0..count {
                    items.push(Self::parse_from_lines(lines)?);
                }
                Ok(RespValue::Array(Some(items)))
            }
            _ => Err(RespValueParseError::InvalidRespType),
        }
    }

    pub fn serialize(&self) -> String {
        match self {
            RespValue::SimpleString(s) => format!("+{}\r\n", s),
            RespValue::Error(e) => format!("-{}\r\n", e),
            RespValue::Integer(i) => format!(":{}\r\n", i),
            RespValue::BulkString(Some(s)) => format!("${}\r\n{}\r\n", s.len(), s),
            RespValue::BulkString(None) => "$-1\r\n".to_string(),
            RespValue::Array(Some(arr)) => {
                let mut result = format!("*{}\r\n", arr.len());
                for item in arr {
                    result.push_str(&item.serialize());
                }
                result
            }
            RespValue::Array(None) => "*-1\r\n".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serialize_simple_string() {
        assert_eq!(RespValue::SimpleString("OK".to_string()).serialize(), "+OK\r\n");
    }

    #[test]
    fn test_serialize_error() {
        assert_eq!(RespValue::Error("ERR bad".to_string()).serialize(), "-ERR bad\r\n");
    }

    #[test]
    fn test_serialize_integer() {
        assert_eq!(RespValue::Integer(42).serialize(), ":42\r\n");
    }

    #[test]
    fn test_serialize_bulk_string() {
        assert_eq!(RespValue::BulkString(Some("Hello".to_string())).serialize(), "$5\r\nHello\r\n");
    }

    #[test]
    fn test_serialize_null_bulk_string() {
        assert_eq!(RespValue::BulkString(None).serialize(), "$-1\r\n");
    }

    #[test]
    fn test_serialize_array() {
        let arr = RespValue::Array(Some(vec![
            RespValue::BulkString(Some("GET".to_string())),
            RespValue::BulkString(Some("foo".to_string())),
        ]));
        assert_eq!(arr.serialize(), "*2\r\n$3\r\nGET\r\n$3\r\nfoo\r\n");
    }

    // --- parse ---

    #[test]
    fn test_parse_simple_string() {
        let result = RespValue::parse("+OK\r\n").unwrap();
        assert_eq!(result, RespValue::SimpleString("OK".to_string()));
    }

    #[test]
    fn test_parse_error() {
        let result = RespValue::parse("-ERR bad\r\n").unwrap();
        assert_eq!(result, RespValue::Error("ERR bad".to_string()));
    }

    #[test]
    fn test_parse_integer() {
        let result = RespValue::parse(":42\r\n").unwrap();
        assert_eq!(result, RespValue::Integer(42));
    }

    #[test]
    fn test_parse_negative_integer() {
        let result = RespValue::parse(":-7\r\n").unwrap();
        assert_eq!(result, RespValue::Integer(-7));
    }

    #[test]
    fn test_parse_bulk_string() {
        let result = RespValue::parse("$5\r\nHello\r\n").unwrap();
        assert_eq!(result, RespValue::BulkString(Some("Hello".to_string())));
    }

    #[test]
    fn test_parse_null_bulk_string() {
        let result = RespValue::parse("$-1\r\n").unwrap();
        assert_eq!(result, RespValue::BulkString(None));
    }

    #[test]
    fn test_parse_array() {
        let result = RespValue::parse("*2\r\n$3\r\nGET\r\n$3\r\nfoo\r\n").unwrap();
        assert_eq!(result, RespValue::Array(Some(vec![
            RespValue::BulkString(Some("GET".to_string())),
            RespValue::BulkString(Some("foo".to_string())),
        ])));
    }

    #[test]
    fn test_parse_null_array() {
        let result = RespValue::parse("*-1\r\n").unwrap();
        assert_eq!(result, RespValue::Array(None));
    }

    #[test]
    fn test_parse_set_command_array() {
        let result = RespValue::parse("*3\r\n$3\r\nSET\r\n$3\r\nfoo\r\n$3\r\nbar\r\n").unwrap();
        assert_eq!(result, RespValue::Array(Some(vec![
            RespValue::BulkString(Some("SET".to_string())),
            RespValue::BulkString(Some("foo".to_string())),
            RespValue::BulkString(Some("bar".to_string())),
        ])));
    }

    #[test]
    fn test_parse_invalid_type() {
        let result = RespValue::parse("?invalid\r\n");
        assert_eq!(result, Err(RespValueParseError::InvalidRespType));
    }

    #[test]
    fn test_parse_invalid_integer() {
        let result = RespValue::parse(":abc\r\n");
        assert_eq!(result, Err(RespValueParseError::InvalidInteger));
    }

    // round-trip: parse then serialize should give back the input
    #[test]
    fn test_roundtrip_array_command() {
        let input = "*2\r\n$3\r\nGET\r\n$3\r\nfoo\r\n";
        let result = RespValue::parse(input).unwrap();
        assert_eq!(result.serialize(), input);
    }

    #[test]
    fn test_roundtrip_set_with_expiry() {
        let input = "*5\r\n$3\r\nSET\r\n$3\r\nfoo\r\n$3\r\nbar\r\n$2\r\nEX\r\n$2\r\n60\r\n";
        let result = RespValue::parse(input).unwrap();
        assert_eq!(result.serialize(), input);
    }
}