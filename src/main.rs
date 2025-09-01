use sha1::{Digest, Sha1};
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
            let decode_value = decode::decode_bencoded_value(&file_contents);
            let info_dict = decode_value.get("info").unwrap();
            println!(
                "Tracker URL: {}",
                decode_value.get("announce").unwrap().as_str().unwrap()
            );
            println!("Length: {}", info_dict.get("length").unwrap());
            let mut hasher = Sha1::new();
            hasher.update(decode::encoder(info_dict));
            println!("Info Hash: {}", hex::encode(hasher.finalize()));
            println!(
                "Piece Length: {}",
                info_dict
                    .get("piece length")
                    .expect("piece length doesn't exist")
            );
            println!("Piece Hashed:");
            let piece = info_dict
                .get("pieces")
                .expect("pieces doesn't exits")
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_i64().unwrap() as u8)
                .collect::<Vec<u8>>();
            for part in piece.chunks(20) {
                println!("{}", hex::encode(part));
            }
        }
        _ => println!("unknown command: {}", args[1]),
    }
}
