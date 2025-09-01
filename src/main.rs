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
        "peers" => {
            let file = &args[2];
            let file_contents = std::fs::read(file).expect("File error.");
            let decode_value = decode::decode_bencoded_value(&file_contents);
            let info_dict = decode_value.get("info").unwrap();
            let mut hasher = Sha1::new();
            hasher.update(decode::encoder(info_dict));
            let info_hash = hasher.finalize().into_iter().collect::<Vec<u8>>();

            let resp = reqwest::blocking::get(format!(
                "{}?info_hash={}&peer_id={}&port={}&uploaded={}&downloaded={}&left={}&compact={}",
                decode_value.get("announce").unwrap().as_str().unwrap(),
                urlencoding::encode_binary(&info_hash),
                "00000111110000011111",
                "6881",
                "0",
                "0",
                info_dict.get("length").unwrap(),
                "1",
            ))
            .unwrap()
            .bytes()
            .unwrap();
            let decoded_resp = decode::decode_bencoded_value(&resp);
            let peers_list = decoded_resp
                .get("peers")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_i64().unwrap())
                .collect::<Vec<i64>>();
            for slice in peers_list.chunks(6) {
                println!(
                    "{}.{}.{}.{}:{}",
                    slice[0],
                    slice[1],
                    slice[2],
                    slice[3],
                    slice[4] * 256 + slice[5]
                );
            }
        }
        _ => println!("unknown command: {}", args[1]),
    }
}
