use serde_json;
use std::collections::HashMap;
// pub fn decode_bencoded_value(encoded_value: &str) -> serde_json::Value {
//     // If encoded_value starts with a digit, it's a number
//     if encoded_value.chars().next().unwrap().is_digit(10) {
//         // Example: "5:hello" -> "hello"
//         let colon_index = encoded_value.find(':').unwrap();
//         let number_string = &encoded_value[..colon_index];
//         let number = number_string.parse::<usize>().unwrap();
//         let string = &encoded_value[colon_index + 1..colon_index + 1 + number];
//         return serde_json::Value::String(string.to_string());
//     } else if (encoded_value.starts_with('i') && encoded_value.ends_with('e')) {
//         let end = encoded_value
//             .find('e')
//             .expect("integer should end with \'e\'");
//         let num = encoded_value[1..end - 1].parse::<i64>().unwrap();
//         serde_json::json!(num)
//     } else {
//         panic!("Unhandled encoded value: {}", encoded_value)
//     }
// }

pub fn decode_bencoded_value(encoded_value: &str) -> serde_json::Value {
    decoder(encoded_value, 0).0
}

fn decoder(s: &str, start_index: usize) -> (serde_json::Value, usize) {
    // println!("{}, {}", s, start_index);
    match s.chars().next() {
        None => (serde_json::Value::Null, start_index),
        Some(c) => match c {
            'e' => (serde_json::Value::Null, start_index + 1),
            '0'..='9' => {
                let colon_index = s.find(':').expect("String should contain \':\'.");
                let length = s[..colon_index].parse::<usize>().unwrap();
                (
                    serde_json::json!(s[colon_index + 1..colon_index + 1 + length]),
                    start_index + colon_index + length + 1,
                )
            }
            'i' => {
                let end = s.find('e').expect("Integer should end with an \'e\'.");
                let num = s[1..end].parse::<i64>().unwrap();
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
            _ => todo!(),
        },
    }
}
