use sha1::{Digest, Sha1};
use std::env;
use std::io::{Read, Write};
use std::net::TcpStream;

pub mod decode;

fn peer_id_gen() -> [u8; 20] {
    [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1]
}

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
        "handshake" => {
            let file = &args[2];
            let ip_addr = &args[3];

            let mut stream = TcpStream::connect(ip_addr).unwrap();

            let file_contents = std::fs::read(file).expect("File error.");
            let decode_value = decode::decode_bencoded_value(&file_contents);
            let info_dict = decode_value.get("info").unwrap();
            let mut hasher = Sha1::new();
            hasher.update(decode::encoder(info_dict));
            let info_hash = hasher.finalize().into_iter().collect::<Vec<u8>>();
            let pstr = b"BitTorrent protocol";

            let mut handshake_content = Vec::new();
            handshake_content.push(pstr.len() as u8);
            handshake_content.extend_from_slice(pstr);
            handshake_content.extend_from_slice(&[0u8; 8]);
            handshake_content.extend_from_slice(&info_hash);
            handshake_content.extend_from_slice(&peer_id_gen());

            stream.write_all(&handshake_content).unwrap();

            let mut buffer = [0u8; 68];
            stream.read_exact(&mut buffer).unwrap();

            println!("Peer ID: {}", hex::encode(&buffer[48..68]));
        }
        _ => println!("unknown command: {}", args[1]),
    }
}
