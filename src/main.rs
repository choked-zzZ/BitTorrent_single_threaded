use std::env;

pub mod decode;

fn main() {
    let args: Vec<String> = env::args().collect();
    let command = &args[1];

    match command.as_str() {
        "decode" => {
            let encoded_value = &args[2].bytes().collect::<Vec<_>>();
            let decoded_value = decode::decode_bencoded_value(encoded_value);
            println!("{}", decoded_value);
        }
        "info" => {
            let file = &args[2];
            let file_contents = std::fs::read(file).expect("File error.");
            let decode = decode::decode_bencoded_value(&file_contents);
            println!(
                "Tracker URL: {}",
                decode.get("announce").unwrap().as_str().unwrap()
            );
            println!(
                "Length: {}",
                decode.get("info").unwrap().get("length").unwrap()
            );
        }
        _ => println!("unknown command: {}", args[1]),
    }
}
