use serde_json;
use std::collections::HashMap;
use std::str::from_utf8;

pub fn decode_bencoded_value(encoded_value: &[u8]) -> serde_json::Value {
    decoder(encoded_value, 0).0
}

fn decoder(s: &[u8], start_index: usize) -> (serde_json::Value, usize) {
    // println!("{}, {}", s, start_index);
    match s.iter().next() {
        None => (serde_json::Value::Null, start_index),
        Some(&c) => match c as char {
            'e' => (serde_json::Value::Null, start_index + 1),
            '0'..='9' => {
                let colon_index = s
                    .iter()
                    .position(|&x| x == b':')
                    .expect("String should contain \':\'.");
                let length = from_utf8(&s[..colon_index])
                    .expect("from_utf8 method error.")
                    .parse::<usize>()
                    .expect("parse to usize method error.");
                let raw_byte = &s[colon_index + 1..colon_index + 1 + length];
                // println!("{raw_byte:?}");
                match from_utf8(raw_byte) {
                    Ok(s) => (serde_json::json!(s), start_index + colon_index + length + 1),
                    Err(_) => (
                        serde_json::json!(raw_byte),
                        // serde_json::json!("1"),
                        start_index + colon_index + length + 1,
                    ),
                }
            }
            'i' => {
                let end = s
                    .iter()
                    .position(|&x| x == b'e')
                    .expect("Integer should end with an \'e\'.");
                let num = from_utf8(&s[1..end])
                    .expect("from_utf8 method error.")
                    .parse::<i64>()
                    .expect("parse to i64 method error.");
                (serde_json::json!(num), start_index + end + 1)
            }
            'l' => {
                let mut array = Vec::new();
                let mut new_start_index = start_index + 1;
                let mut res_val;
                loop {
                    (res_val, new_start_index) =
                        decoder(&s[new_start_index - start_index..], new_start_index);
                    if res_val == serde_json::Value::Null {
                        break;
                    }
                    array.push(res_val);
                }
                (serde_json::json!(array), new_start_index)
            }
            'd' => {
                let mut map = HashMap::new();
                let mut new_start_index = start_index + 1;
                let mut key_val;
                let mut value_val;
                loop {
                    (key_val, new_start_index) =
                        decoder(&s[new_start_index - start_index..], new_start_index);
                    if key_val == serde_json::Value::Null {
                        break;
                    }
                    (value_val, new_start_index) =
                        decoder(&s[new_start_index - start_index..], new_start_index);
                    map.insert(key_val, value_val);
                }
                (serde_json::json!(map), new_start_index)
            }
            c => {
                println!("{c}");
                todo!()
            }
        },
    }
}

pub fn encoder(val: &serde_json::Value) -> Vec<u8> {
    match val {
        serde_json::Value::Null => unreachable!(),
        serde_json::Value::Number(num) => {
            let mut res = vec![b'i'];
            res.extend(num.to_string().bytes());
            res.push(b'e');
            res
        }
        serde_json::Value::String(s) => {
            let bytes = s.bytes().collect::<Vec<u8>>();
            let length = bytes.len();
            let mut res = Vec::new();
            res.extend(length.to_string().bytes());
            res.push(b':');
            res.extend(bytes);
            res
        }
        serde_json::Value::Object(mp) => {
            let mut res = vec![b'd'];
            for (key, val) in mp.iter() {
                res.extend(encoder(&serde_json::Value::String(key.clone())));
                res.extend(encoder(val));
            }
            res.push(b'e');
            res
        }
        serde_json::Value::Array(vec) => {
            let bytes = vec
                .iter()
                .map(|x| x.as_i64().unwrap() as u8)
                .collect::<Vec<_>>();
            let mut res = Vec::new();
            res.extend(bytes.len().to_string().bytes());
            res.push(b':');
            res.extend(bytes);
            res
        }
        _ => unreachable!(),
    }
}
