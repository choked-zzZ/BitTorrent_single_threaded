use sha1::{Digest, Sha1};
use std::env;
use std::fs::OpenOptions;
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
        "download_piece" => {
            let download_addr = &args[3];
            let file = &args[4];
            let file_contents = std::fs::read(file).expect("File error.");
            let decode_value = decode::decode_bencoded_value(&file_contents);
            let piece_index = args[5].parse::<usize>().unwrap();
            let info_dict = decode_value.get("info").unwrap();
            let file_length = info_dict.get("length").unwrap().as_u64().unwrap();
            let piece_length = info_dict.get("piece length").unwrap().as_u64().unwrap();
            let mut hasher = Sha1::new();
            hasher.update(decode::encoder(info_dict));
            let info_hash = hasher.finalize().into_iter().collect::<Vec<u8>>();
            let mut f = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(download_addr)
                .expect("Open file err.");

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
            println!("{:?}", resp);
            let decoded_resp = decode::decode_bencoded_value(&resp);
            let peers_list = decoded_resp
                .get("peers")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_i64().unwrap())
                .collect::<Vec<i64>>();
            let mut peers_ip_addrs = Vec::new();
            for slice in peers_list.chunks(6) {
                peers_ip_addrs.push(format!(
                    "{}.{}.{}.{}:{}",
                    slice[0],
                    slice[1],
                    slice[2],
                    slice[3],
                    slice[4] * 256 + slice[5]
                ));
            }
            let mut stream = TcpStream::connect(&peers_ip_addrs[0]).unwrap();

            let pstr = b"BitTorrent protocol";

            let mut handshake_content = Vec::new();
            handshake_content.push(pstr.len() as u8);
            handshake_content.extend_from_slice(pstr);
            handshake_content.extend_from_slice(&[0u8; 8]);
            handshake_content.extend_from_slice(&info_hash);
            handshake_content.extend_from_slice(&peer_id_gen());

            stream.write_all(&handshake_content).unwrap();

            let mut handshake_buffer = [0u8; 68];
            stream.read_exact(&mut handshake_buffer).unwrap();

            // let (msg_type, payload) = peer_message_reader(&mut stream).unwrap();
            let mut msg_type = 9u8;
            while msg_type != 5 {
                (msg_type, _) = peer_message_reader(&mut stream).unwrap();
            }

            stream.write_all(&[0, 0, 0, 1, 2]).unwrap();

            while msg_type != 1 {
                (msg_type, _) = peer_message_reader(&mut stream).unwrap();
            }

            let mut piece_data = Vec::new();
            let block_size = 1u32 << 14;
            let total_pieces = file_length.div_ceil(piece_length);
            let is_last_piece = piece_index == total_pieces as usize - 1;

            let mut remaining_size = if is_last_piece {
                file_length % piece_length
            } else {
                piece_length
            } as u32;
            println!("total size:{}", remaining_size);
            let mut offset = 0u32;
            while remaining_size > 0 {
                msg_type = 0;
                let mut payload_write = Vec::new();
                let mut payload_read = Vec::new();
                let single_block_size = remaining_size.min(block_size);
                remaining_size -= single_block_size;
                payload_write.extend_from_slice(&13u32.to_be_bytes());
                payload_write.push(6);
                payload_write.extend_from_slice(&(piece_index as u32).to_be_bytes());
                payload_write.extend_from_slice(&offset.to_be_bytes());
                payload_write.extend_from_slice(&single_block_size.to_be_bytes());
                stream.write_all(&payload_write).unwrap();
                while msg_type != 7 {
                    (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                }
                println!("the len: {} ", payload_read.len(),);
                let (index, rest) = payload_read.split_at(4);
                let (begin, block) = rest.split_at(4);
                let index = u32::from_be_bytes(index.try_into().unwrap());
                assert_eq!(index as usize, piece_index);
                let _begin = u32::from_be_bytes(begin.try_into().unwrap());
                if index as usize != piece_index {
                    eprintln!("index {index} is different from the request index {piece_index}");
                }
                piece_data.extend_from_slice(block);
                offset += single_block_size;
            }
            // assert_eq!(offset as u64, piece_length);
            println!("{} {}", offset, piece_length);
            f.write_all(&piece_data).expect("Write in error");

            // let file_offset = piece_length * index as u64 + begin as u64;

            // std::fs::write(download_addr, &payload_read[8..]).unwrap();
            println!("Success");
        }
        "download" => {
            let download_addr = &args[3];
            let file = &args[4];
            let file_contents = std::fs::read(file).expect("File error.");
            let decode_value = decode::decode_bencoded_value(&file_contents);
            let info_dict = decode_value.get("info").unwrap();
            let file_length = info_dict.get("length").unwrap().as_u64().unwrap();
            let piece_length = info_dict.get("piece length").unwrap().as_u64().unwrap();
            let mut hasher = Sha1::new();
            hasher.update(decode::encoder(info_dict));
            let info_hash = hasher.finalize().into_iter().collect::<Vec<u8>>();
            let mut f = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(download_addr)
                .expect("Open file err.");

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
            println!("{:?}", resp);
            let decoded_resp = decode::decode_bencoded_value(&resp);
            let peers_list = decoded_resp
                .get("peers")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_i64().unwrap())
                .collect::<Vec<i64>>();
            let mut peers_ip_addrs = Vec::new();
            for slice in peers_list.chunks(6) {
                peers_ip_addrs.push(format!(
                    "{}.{}.{}.{}:{}",
                    slice[0],
                    slice[1],
                    slice[2],
                    slice[3],
                    slice[4] * 256 + slice[5]
                ));
            }
            let mut stream = TcpStream::connect(&peers_ip_addrs[0]).unwrap();

            let pstr = b"BitTorrent protocol";

            let mut handshake_content = Vec::new();
            handshake_content.push(pstr.len() as u8);
            handshake_content.extend_from_slice(pstr);
            handshake_content.extend_from_slice(&[0u8; 8]);
            handshake_content.extend_from_slice(&info_hash);
            handshake_content.extend_from_slice(&peer_id_gen());

            stream.write_all(&handshake_content).unwrap();

            let mut handshake_buffer = [0u8; 68];
            stream.read_exact(&mut handshake_buffer).unwrap();

            // let (msg_type, payload) = peer_message_reader(&mut stream).unwrap();
            let mut msg_type = 9u8;
            while msg_type != 5 {
                (msg_type, _) = peer_message_reader(&mut stream).unwrap();
            }

            stream.write_all(&[0, 0, 0, 1, 2]).unwrap();

            while msg_type != 1 {
                (msg_type, _) = peer_message_reader(&mut stream).unwrap();
            }

            // let mut entire_file_data = Vec::new();
            let pieces_number_count = file_length.div_ceil(piece_length);
            for piece_index in 0..pieces_number_count {
                let mut piece_data = Vec::new();
                let block_size = 1u32 << 14;
                let is_last_piece = piece_index == pieces_number_count - 1;

                let mut remaining_size = if is_last_piece {
                    file_length % piece_length
                } else {
                    piece_length
                } as u32;
                println!("total size:{}", remaining_size);
                let mut offset = 0u32;
                while remaining_size > 0 {
                    msg_type = 0;
                    let mut payload_write = Vec::new();
                    let mut payload_read = Vec::new();
                    let single_block_size = remaining_size.min(block_size);
                    remaining_size -= single_block_size;
                    payload_write.extend_from_slice(&13u32.to_be_bytes());
                    payload_write.push(6);
                    payload_write.extend_from_slice(&(piece_index as u32).to_be_bytes());
                    payload_write.extend_from_slice(&offset.to_be_bytes());
                    payload_write.extend_from_slice(&single_block_size.to_be_bytes());
                    stream.write_all(&payload_write).unwrap();
                    while msg_type != 7 {
                        (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                    }
                    println!("the len: {} ", payload_read.len(),);
                    let (index, rest) = payload_read.split_at(4);
                    let (begin, block) = rest.split_at(4);
                    let index = u32::from_be_bytes(index.try_into().unwrap());
                    assert_eq!(index as u64, piece_index);
                    let _begin = u32::from_be_bytes(begin.try_into().unwrap());
                    if index as u64 != piece_index {
                        eprintln!(
                            "index {index} is different from the request index {piece_index}"
                        );
                    }
                    piece_data.extend_from_slice(block);
                    offset += single_block_size;
                }
                // assert_eq!(offset as u64, piece_length);
                println!("{} {}", offset, piece_length);
                f.write_all(&piece_data).expect("Write in error");
                // entire_file_data.push(piece_data);

                // let file_offset = piece_length * index as u64 + begin as u64;

                // std::fs::write(download_addr, &payload_read[8..]).unwrap();
                println!("Success");
            }
        }
        "magnet_parse" => {
            let magnet_link = &args[2];
            let hash_index = magnet_link.find("urn:btih:").unwrap() + "urn:btih:".len();
            let file_name_index = magnet_link.find("&dn=").unwrap() + "&dn=".len();
            let info_hash = &magnet_link[hash_index..hash_index + 40];
            let tracker_url_index = magnet_link.find("&tr=").unwrap() + "&tr=".len();
            let _file_name = &magnet_link[file_name_index..tracker_url_index - 4];
            let tracker_url = urlencoding::decode(&magnet_link[tracker_url_index..])
                .expect("Decoding tracker url failed.");
            println!("Tracker URL: {}", tracker_url);
            println!("Info Hash: {}", info_hash);
        }
        "magnet_handshake" => {
            let magnet_link = &args[2];
            let hash_index = magnet_link.find("urn:btih:").unwrap() + "urn:btih:".len();
            let file_name_index = magnet_link.find("&dn=").unwrap() + "&dn=".len();
            let tracker_url_index = magnet_link.find("&tr=").unwrap() + "&tr=".len();
            let info_hash = hex::decode(&magnet_link[hash_index..hash_index + 40]).unwrap();
            let _file_name = &magnet_link[file_name_index..tracker_url_index - 4];
            let tracker_url = urlencoding::decode(&magnet_link[tracker_url_index..])
                .expect("Decoding tracker url failed.");
            assert_eq!(info_hash.len(), 20);
            println!("{tracker_url}");
            let resp = reqwest::blocking::get(format!(
                "{}?info_hash={}&peer_id={}&port={}&uploaded={}&downloaded={}&left={}&compact={}",
                tracker_url,
                urlencoding::encode_binary(&info_hash),
                "00000111110000011111",
                "6881",
                "0",
                "0",
                "999", //just a made up value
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
            let mut peers_ip_addrs = Vec::new();
            for slice in peers_list.chunks(6) {
                peers_ip_addrs.push(format!(
                    "{}.{}.{}.{}:{}",
                    slice[0],
                    slice[1],
                    slice[2],
                    slice[3],
                    slice[4] * 256 + slice[5]
                ));
            }

            let mut stream = TcpStream::connect(&peers_ip_addrs[0]).unwrap();

            let pstr = b"BitTorrent protocol";

            let mut handshake_content = Vec::new();
            handshake_content.push(pstr.len() as u8);
            handshake_content.extend_from_slice(pstr);
            handshake_content.extend_from_slice(&[0u8, 0, 0, 0, 0, 16, 0, 0]);
            handshake_content.extend_from_slice(&info_hash);
            handshake_content.extend_from_slice(&peer_id_gen());

            stream.write_all(&handshake_content).unwrap();

            let mut handshake_buffer = [0u8; 68];
            stream.read_exact(&mut handshake_buffer).unwrap();

            let peer_id = &handshake_buffer[48..];
            println!("Peer ID: {}", hex::encode(peer_id));

            let mut msg_type = 9u8;
            while msg_type != 5 {
                (msg_type, _) = peer_message_reader(&mut stream).unwrap();
            }

            let extension_support = handshake_buffer[25] != 0;

            if extension_support {
                let mut dict = serde_json::Map::new();
                let mut extension_dict = serde_json::Map::new();
                extension_dict.insert(
                    "ut_metadata".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(1)),
                );
                dict.insert("m".to_owned(), serde_json::Value::Object(extension_dict));
                let bencoded_dict = decode::encoder(&serde_json::Value::Object(dict));
                let ext_hs_len = (1 + 1 + bencoded_dict.len() as u32).to_be_bytes();

                let mut extension_handshake = Vec::new();

                extension_handshake.extend_from_slice(&ext_hs_len);
                extension_handshake.push(20u8);
                extension_handshake.push(0u8);
                extension_handshake.extend_from_slice(&bencoded_dict);

                stream.write_all(&extension_handshake).unwrap();

                let mut payload_read = Vec::new();
                while msg_type != 20 {
                    (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                }
                let peer_extension_dict = decode::decode_bencoded_value(&payload_read[1..]);
                let peer_metadata_ext_id = peer_extension_dict
                    .get("m")
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .get("ut_metadata")
                    .unwrap()
                    .as_i64()
                    .unwrap();
                println!("Peer Metadata Extension ID: {peer_metadata_ext_id}");
            }
        }
        "magnet_info" => {
            let magnet_link = &args[2];
            let hash_index = magnet_link.find("urn:btih:").unwrap() + "urn:btih:".len();
            let file_name_index = magnet_link.find("&dn=").unwrap() + "&dn=".len();
            let tracker_url_index = magnet_link.find("&tr=").unwrap() + "&tr=".len();
            let info_hash = hex::decode(&magnet_link[hash_index..hash_index + 40]).unwrap();
            let _file_name = &magnet_link[file_name_index..tracker_url_index - 4];
            let tracker_url = urlencoding::decode(&magnet_link[tracker_url_index..])
                .expect("Decoding tracker url failed.");
            assert_eq!(info_hash.len(), 20);
            println!("Tracker URL: {tracker_url}");
            let resp = reqwest::blocking::get(format!(
                "{}?info_hash={}&peer_id={}&port={}&uploaded={}&downloaded={}&left={}&compact={}",
                tracker_url,
                urlencoding::encode_binary(&info_hash),
                "00000111110000011111",
                "6881",
                "0",
                "0",
                "999", //just a made up value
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
            let mut peers_ip_addrs = Vec::new();
            for slice in peers_list.chunks(6) {
                peers_ip_addrs.push(format!(
                    "{}.{}.{}.{}:{}",
                    slice[0],
                    slice[1],
                    slice[2],
                    slice[3],
                    slice[4] * 256 + slice[5]
                ));
            }

            let mut stream = TcpStream::connect(&peers_ip_addrs[0]).unwrap();

            let pstr = b"BitTorrent protocol";

            let mut handshake_content = Vec::new();
            handshake_content.push(pstr.len() as u8);
            handshake_content.extend_from_slice(pstr);
            handshake_content.extend_from_slice(&[0u8, 0, 0, 0, 0, 16, 0, 0]);
            handshake_content.extend_from_slice(&info_hash);
            handshake_content.extend_from_slice(&peer_id_gen());

            stream.write_all(&handshake_content).unwrap();

            let mut handshake_buffer = [0u8; 68];
            stream.read_exact(&mut handshake_buffer).unwrap();

            let peer_id = &handshake_buffer[48..];
            // println!("Peer ID: {}", hex::encode(peer_id));

            let mut msg_type = 9u8;
            while msg_type != 5 {
                (msg_type, _) = peer_message_reader(&mut stream).unwrap();
            }

            let extension_support = handshake_buffer[25] != 0;

            if extension_support {
                let mut dict = serde_json::Map::new();
                let mut extension_dict = serde_json::Map::new();
                extension_dict.insert(
                    "ut_metadata".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(1)),
                );
                dict.insert("m".to_owned(), serde_json::Value::Object(extension_dict));
                let bencoded_dict = decode::encoder(&serde_json::Value::Object(dict));
                let ext_hs_len = (1 + 1 + bencoded_dict.len() as u32).to_be_bytes();

                let mut extension_handshake = Vec::new();

                extension_handshake.extend_from_slice(&ext_hs_len);
                extension_handshake.push(20u8);
                extension_handshake.push(0u8);
                extension_handshake.extend_from_slice(&bencoded_dict);

                stream.write_all(&extension_handshake).unwrap();

                let mut payload_read = Vec::new();
                while msg_type != 20 {
                    (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                }
                let peer_extension_dict = decode::decode_bencoded_value(&payload_read[1..]);
                let peer_metadata_ext_id = peer_extension_dict
                    .get("m")
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .get("ut_metadata")
                    .unwrap()
                    .as_i64()
                    .unwrap() as u8;
                // println!("Peer Metadata Extension ID: {peer_metadata_ext_id}");

                let mut payload_write = Vec::new();
                let mut dict = serde_json::Map::new();
                dict.insert(
                    "msg_type".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(0)),
                );
                dict.insert(
                    "piece".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(0)),
                );
                // let bencoded_dict = decode::encoder(&serde_json::Value::Object(dict));
                let bencoded_dict =
                    serde_bencode::to_bytes(&serde_json::Value::Object(dict)).unwrap();
                println!("{}", &str::from_utf8(&bencoded_dict).unwrap());

                payload_write
                    .extend_from_slice(&(1 + 1 + bencoded_dict.len() as u32).to_be_bytes());
                payload_write.push(20);
                payload_write.push(peer_metadata_ext_id);
                payload_write.extend_from_slice(&bencoded_dict);

                stream.write_all(&payload_write).unwrap();

                msg_type = 0;
                while msg_type != 20 {
                    (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                }

                let mut payload_bencoded_dict = payload_read.split_off(1);
                let (metadata_info_dict, index) = decode::decoder(&payload_bencoded_dict, 0);
                assert_eq!(
                    metadata_info_dict.get("msg_type").unwrap().as_i64(),
                    Some(1)
                );
                assert_eq!(metadata_info_dict.get("piece").unwrap().as_i64(), Some(0));
                let total_size = metadata_info_dict
                    .get("total_size")
                    .unwrap()
                    .as_i64()
                    .unwrap() as usize;
                assert_eq!(total_size, payload_bencoded_dict.len() - index);

                let bencoded_metadata = payload_bencoded_dict.split_off(index);
                let metadata = decode::decode_bencoded_value(&bencoded_metadata);

                println!("This is the metadata_info_dict: {metadata_info_dict}");
                println!("This is the metadata: {metadata}");

                println!("Length: {}", metadata.get("length").unwrap());
                println!("Info Hash: {}", hex::encode(&info_hash));
                println!("Piece Length: {}", metadata.get("piece length").unwrap());
                println!("Piece Hashes: ");
                let pieces_hashes = metadata
                    .get("pieces")
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_i64().unwrap() as u8)
                    .collect::<Vec<_>>();
                for i in (0..pieces_hashes.len()).step_by(20) {
                    println!("{}", hex::encode(&pieces_hashes[i..i + 20]));
                }
            }
        }
        "magnet_download_piece" => {
            let download_addr = &args[3];
            let piece_index = args[5].parse::<usize>().unwrap();
            let mut f = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(download_addr)
                .expect("Open file err.");
            let magnet_link = &args[4];
            let hash_index = magnet_link.find("urn:btih:").unwrap() + "urn:btih:".len();
            let file_name_index = magnet_link.find("&dn=").unwrap() + "&dn=".len();
            let tracker_url_index = magnet_link.find("&tr=").unwrap() + "&tr=".len();
            let info_hash = hex::decode(&magnet_link[hash_index..hash_index + 40]).unwrap();
            let _file_name = &magnet_link[file_name_index..tracker_url_index - 4];
            let tracker_url = urlencoding::decode(&magnet_link[tracker_url_index..])
                .expect("Decoding tracker url failed.");
            assert_eq!(info_hash.len(), 20);
            println!("Tracker URL: {tracker_url}");
            let resp = reqwest::blocking::get(format!(
                "{}?info_hash={}&peer_id={}&port={}&uploaded={}&downloaded={}&left={}&compact={}",
                tracker_url,
                urlencoding::encode_binary(&info_hash),
                "00000111110000011111",
                "6881",
                "0",
                "0",
                "999", //just a made up value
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
            let mut peers_ip_addrs = Vec::new();
            for slice in peers_list.chunks(6) {
                peers_ip_addrs.push(format!(
                    "{}.{}.{}.{}:{}",
                    slice[0],
                    slice[1],
                    slice[2],
                    slice[3],
                    slice[4] * 256 + slice[5]
                ));
            }

            let mut stream = TcpStream::connect(&peers_ip_addrs[0]).unwrap();

            let pstr = b"BitTorrent protocol";

            let mut handshake_content = Vec::new();
            handshake_content.push(pstr.len() as u8);
            handshake_content.extend_from_slice(pstr);
            handshake_content.extend_from_slice(&[0u8, 0, 0, 0, 0, 16, 0, 0]);
            handshake_content.extend_from_slice(&info_hash);
            handshake_content.extend_from_slice(&peer_id_gen());

            stream.write_all(&handshake_content).unwrap();

            let mut handshake_buffer = [0u8; 68];
            stream.read_exact(&mut handshake_buffer).unwrap();

            let peer_id = &handshake_buffer[48..];
            // println!("Peer ID: {}", hex::encode(peer_id));

            let mut msg_type = 9u8;
            while msg_type != 5 {
                (msg_type, _) = peer_message_reader(&mut stream).unwrap();
            }

            let extension_support = handshake_buffer[25] != 0;

            if extension_support {
                let mut dict = serde_json::Map::new();
                let mut extension_dict = serde_json::Map::new();
                extension_dict.insert(
                    "ut_metadata".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(1)),
                );
                dict.insert("m".to_owned(), serde_json::Value::Object(extension_dict));
                let bencoded_dict = decode::encoder(&serde_json::Value::Object(dict));
                let ext_hs_len = (1 + 1 + bencoded_dict.len() as u32).to_be_bytes();

                let mut extension_handshake = Vec::new();

                extension_handshake.extend_from_slice(&ext_hs_len);
                extension_handshake.push(20u8);
                extension_handshake.push(0u8);
                extension_handshake.extend_from_slice(&bencoded_dict);

                stream.write_all(&extension_handshake).unwrap();

                let mut payload_read = Vec::new();
                while msg_type != 20 {
                    (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                }
                let peer_extension_dict = decode::decode_bencoded_value(&payload_read[1..]);
                let peer_metadata_ext_id = peer_extension_dict
                    .get("m")
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .get("ut_metadata")
                    .unwrap()
                    .as_i64()
                    .unwrap() as u8;
                // println!("Peer Metadata Extension ID: {peer_metadata_ext_id}");

                let mut payload_write = Vec::new();
                let mut dict = serde_json::Map::new();
                dict.insert(
                    "msg_type".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(0)),
                );
                dict.insert(
                    "piece".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(0)),
                );
                // let bencoded_dict = decode::encoder(&serde_json::Value::Object(dict));
                let bencoded_dict =
                    serde_bencode::to_bytes(&serde_json::Value::Object(dict)).unwrap();
                println!("{}", &str::from_utf8(&bencoded_dict).unwrap());

                payload_write
                    .extend_from_slice(&(1 + 1 + bencoded_dict.len() as u32).to_be_bytes());
                payload_write.push(20);
                payload_write.push(peer_metadata_ext_id);
                payload_write.extend_from_slice(&bencoded_dict);

                stream.write_all(&payload_write).unwrap();

                msg_type = 0;
                while msg_type != 20 {
                    (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                }

                let mut payload_bencoded_dict = payload_read.split_off(1);
                let (metadata_info_dict, index) = decode::decoder(&payload_bencoded_dict, 0);
                assert_eq!(
                    metadata_info_dict.get("msg_type").unwrap().as_i64(),
                    Some(1)
                );
                assert_eq!(metadata_info_dict.get("piece").unwrap().as_i64(), Some(0));
                let total_size = metadata_info_dict
                    .get("total_size")
                    .unwrap()
                    .as_i64()
                    .unwrap() as usize;
                assert_eq!(total_size, payload_bencoded_dict.len() - index);

                let bencoded_metadata = payload_bencoded_dict.split_off(index);
                let metadata = decode::decode_bencoded_value(&bencoded_metadata);

                println!("This is the metadata_info_dict: {metadata_info_dict}");
                println!("This is the metadata: {metadata}");

                println!("Length: {}", metadata.get("length").unwrap());
                let file_length = metadata.get("length").unwrap().as_i64().unwrap() as u64;
                println!("Info Hash: {}", hex::encode(&info_hash));
                println!("Piece Length: {}", metadata.get("piece length").unwrap());
                let piece_length = metadata.get("piece length").unwrap().as_i64().unwrap() as u64;
                println!("Piece Hashes: ");
                let pieces_hashes = metadata
                    .get("pieces")
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_i64().unwrap() as u8)
                    .collect::<Vec<_>>();
                for i in (0..pieces_hashes.len()).step_by(20) {
                    println!("{}", hex::encode(&pieces_hashes[i..i + 20]));
                }
                // while msg_type != 5 {
                //     (msg_type, _) = peer_message_reader(&mut stream).unwrap();
                // }

                stream.write_all(&[0, 0, 0, 1, 2]).unwrap();

                while msg_type != 1 {
                    (msg_type, _) = peer_message_reader(&mut stream).unwrap();
                }

                let mut piece_data = Vec::new();
                let block_size = 1u32 << 14;
                let total_pieces = file_length.div_ceil(piece_length);
                let is_last_piece = piece_index == total_pieces as usize - 1;

                let mut remaining_size = if is_last_piece {
                    file_length % piece_length
                } else {
                    piece_length
                } as u32;
                println!("total size:{}", remaining_size);
                let mut offset = 0u32;
                while remaining_size > 0 {
                    println!("{remaining_size}");
                    msg_type = 0;
                    let mut payload_write = Vec::new();
                    let mut payload_read = Vec::new();
                    let single_block_size = remaining_size.min(block_size);
                    remaining_size -= single_block_size;
                    payload_write.extend_from_slice(&13u32.to_be_bytes());
                    payload_write.push(6);
                    payload_write.extend_from_slice(&(piece_index as u32).to_be_bytes());
                    payload_write.extend_from_slice(&offset.to_be_bytes());
                    payload_write.extend_from_slice(&single_block_size.to_be_bytes());
                    stream.write_all(&payload_write).unwrap();
                    while msg_type != 7 {
                        (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                    }
                    println!("the len: {} ", payload_read.len(),);
                    let (index, rest) = payload_read.split_at(4);
                    let (begin, block) = rest.split_at(4);
                    let index = u32::from_be_bytes(index.try_into().unwrap());
                    assert_eq!(index as usize, piece_index);
                    let _begin = u32::from_be_bytes(begin.try_into().unwrap());
                    if index as usize != piece_index {
                        eprintln!(
                            "index {index} is different from the request index {piece_index}"
                        );
                    }
                    piece_data.extend_from_slice(block);
                    offset += single_block_size;
                }
                // assert_eq!(offset as u64, piece_length);
                println!("{} {}", offset, piece_length);
                f.write_all(&piece_data).expect("Write in error");

                // let file_offset = piece_length * index as u64 + begin as u64;

                // std::fs::write(download_addr, &payload_read[8..]).unwrap();
                println!("Success");
            }
        }
        "magnet_download" => {
            let download_addr = &args[3];
            let mut f = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(false)
                .open(download_addr)
                .expect("Open file err.");
            let magnet_link = &args[4];
            let hash_index = magnet_link.find("urn:btih:").unwrap() + "urn:btih:".len();
            let file_name_index = magnet_link.find("&dn=").unwrap() + "&dn=".len();
            let tracker_url_index = magnet_link.find("&tr=").unwrap() + "&tr=".len();
            let info_hash = hex::decode(&magnet_link[hash_index..hash_index + 40]).unwrap();
            let _file_name = &magnet_link[file_name_index..tracker_url_index - 4];
            let tracker_url = urlencoding::decode(&magnet_link[tracker_url_index..])
                .expect("Decoding tracker url failed.");
            assert_eq!(info_hash.len(), 20);
            println!("Tracker URL: {tracker_url}");
            let resp = reqwest::blocking::get(format!(
                "{}?info_hash={}&peer_id={}&port={}&uploaded={}&downloaded={}&left={}&compact={}",
                tracker_url,
                urlencoding::encode_binary(&info_hash),
                "00000111110000011111",
                "6881",
                "0",
                "0",
                "999", //just a made up value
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
            let mut peers_ip_addrs = Vec::new();
            for slice in peers_list.chunks(6) {
                peers_ip_addrs.push(format!(
                    "{}.{}.{}.{}:{}",
                    slice[0],
                    slice[1],
                    slice[2],
                    slice[3],
                    slice[4] * 256 + slice[5]
                ));
            }

            let mut stream = TcpStream::connect(&peers_ip_addrs[0]).unwrap();

            let pstr = b"BitTorrent protocol";

            let mut handshake_content = Vec::new();
            handshake_content.push(pstr.len() as u8);
            handshake_content.extend_from_slice(pstr);
            handshake_content.extend_from_slice(&[0u8, 0, 0, 0, 0, 16, 0, 0]);
            handshake_content.extend_from_slice(&info_hash);
            handshake_content.extend_from_slice(&peer_id_gen());

            stream.write_all(&handshake_content).unwrap();

            let mut handshake_buffer = [0u8; 68];
            stream.read_exact(&mut handshake_buffer).unwrap();

            let peer_id = &handshake_buffer[48..];
            // println!("Peer ID: {}", hex::encode(peer_id));

            let mut msg_type = 9u8;
            while msg_type != 5 {
                (msg_type, _) = peer_message_reader(&mut stream).unwrap();
            }

            let extension_support = handshake_buffer[25] != 0;

            if extension_support {
                let mut dict = serde_json::Map::new();
                let mut extension_dict = serde_json::Map::new();
                extension_dict.insert(
                    "ut_metadata".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(1)),
                );
                dict.insert("m".to_owned(), serde_json::Value::Object(extension_dict));
                let bencoded_dict = decode::encoder(&serde_json::Value::Object(dict));
                let ext_hs_len = (1 + 1 + bencoded_dict.len() as u32).to_be_bytes();

                let mut extension_handshake = Vec::new();

                extension_handshake.extend_from_slice(&ext_hs_len);
                extension_handshake.push(20u8);
                extension_handshake.push(0u8);
                extension_handshake.extend_from_slice(&bencoded_dict);

                stream.write_all(&extension_handshake).unwrap();

                let mut payload_read = Vec::new();
                while msg_type != 20 {
                    (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                }
                let peer_extension_dict = decode::decode_bencoded_value(&payload_read[1..]);
                let peer_metadata_ext_id = peer_extension_dict
                    .get("m")
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .get("ut_metadata")
                    .unwrap()
                    .as_i64()
                    .unwrap() as u8;
                // println!("Peer Metadata Extension ID: {peer_metadata_ext_id}");

                let mut payload_write = Vec::new();
                let mut dict = serde_json::Map::new();
                dict.insert(
                    "msg_type".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(0)),
                );
                dict.insert(
                    "piece".to_owned(),
                    serde_json::Value::Number(serde_json::Number::from(0)),
                );
                // let bencoded_dict = decode::encoder(&serde_json::Value::Object(dict));
                let bencoded_dict =
                    serde_bencode::to_bytes(&serde_json::Value::Object(dict)).unwrap();
                println!("{}", &str::from_utf8(&bencoded_dict).unwrap());

                payload_write
                    .extend_from_slice(&(1 + 1 + bencoded_dict.len() as u32).to_be_bytes());
                payload_write.push(20);
                payload_write.push(peer_metadata_ext_id);
                payload_write.extend_from_slice(&bencoded_dict);

                stream.write_all(&payload_write).unwrap();

                msg_type = 0;
                while msg_type != 20 {
                    (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                }

                let mut payload_bencoded_dict = payload_read.split_off(1);
                let (metadata_info_dict, index) = decode::decoder(&payload_bencoded_dict, 0);
                assert_eq!(
                    metadata_info_dict.get("msg_type").unwrap().as_i64(),
                    Some(1)
                );
                assert_eq!(metadata_info_dict.get("piece").unwrap().as_i64(), Some(0));
                let total_size = metadata_info_dict
                    .get("total_size")
                    .unwrap()
                    .as_i64()
                    .unwrap() as usize;
                assert_eq!(total_size, payload_bencoded_dict.len() - index);

                let bencoded_metadata = payload_bencoded_dict.split_off(index);
                let metadata = decode::decode_bencoded_value(&bencoded_metadata);

                println!("This is the metadata_info_dict: {metadata_info_dict}");
                println!("This is the metadata: {metadata}");

                println!("Length: {}", metadata.get("length").unwrap());
                let file_length = metadata.get("length").unwrap().as_i64().unwrap() as u64;
                println!("Info Hash: {}", hex::encode(&info_hash));
                println!("Piece Length: {}", metadata.get("piece length").unwrap());
                let piece_length = metadata.get("piece length").unwrap().as_i64().unwrap() as u64;
                println!("Piece Hashes: ");
                let pieces_hashes = metadata
                    .get("pieces")
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_i64().unwrap() as u8)
                    .collect::<Vec<_>>();
                for i in (0..pieces_hashes.len()).step_by(20) {
                    println!("{}", hex::encode(&pieces_hashes[i..i + 20]));
                }
                // while msg_type != 5 {
                //     (msg_type, _) = peer_message_reader(&mut stream).unwrap();
                // }

                stream.write_all(&[0, 0, 0, 1, 2]).unwrap();

                while msg_type != 1 {
                    (msg_type, _) = peer_message_reader(&mut stream).unwrap();
                }

                let pieces_number_count = file_length.div_ceil(piece_length);
                for piece_index in 0..pieces_number_count {
                    let mut piece_data = Vec::new();
                    let block_size = 1u32 << 14;
                    let is_last_piece = piece_index == pieces_number_count - 1;

                    let mut remaining_size = if is_last_piece {
                        file_length % piece_length
                    } else {
                        piece_length
                    } as u32;
                    println!("total size:{}", remaining_size);
                    let mut offset = 0u32;
                    while remaining_size > 0 {
                        msg_type = 0;
                        let mut payload_write = Vec::new();
                        let mut payload_read = Vec::new();
                        let single_block_size = remaining_size.min(block_size);
                        remaining_size -= single_block_size;
                        payload_write.extend_from_slice(&13u32.to_be_bytes());
                        payload_write.push(6);
                        payload_write.extend_from_slice(&(piece_index as u32).to_be_bytes());
                        payload_write.extend_from_slice(&offset.to_be_bytes());
                        payload_write.extend_from_slice(&single_block_size.to_be_bytes());
                        stream.write_all(&payload_write).unwrap();
                        while msg_type != 7 {
                            (msg_type, payload_read) = peer_message_reader(&mut stream).unwrap();
                        }
                        println!("the len: {} ", payload_read.len(),);
                        let (index, rest) = payload_read.split_at(4);
                        let (begin, block) = rest.split_at(4);
                        let index = u32::from_be_bytes(index.try_into().unwrap());
                        assert_eq!(index as u64, piece_index);
                        let _begin = u32::from_be_bytes(begin.try_into().unwrap());
                        if index as u64 != piece_index {
                            eprintln!(
                                "index {index} is different from the request index {piece_index}"
                            );
                        }
                        piece_data.extend_from_slice(block);
                        offset += single_block_size;
                    }
                    // assert_eq!(offset as u64, piece_length);
                    println!("{} {}", offset, piece_length);
                    f.write_all(&piece_data).expect("Write in error");
                    // entire_file_data.push(piece_data);

                    // let file_offset = piece_length * index as u64 + begin as u64;

                    // std::fs::write(download_addr, &payload_read[8..]).unwrap();
                    println!("Success");
                }
            }
        }
        _ => println!("unknown command: {}", args[1]),
    }
}

fn peer_message_reader(stream: &mut TcpStream) -> Result<(u8, Vec<u8>), ()> {
    let mut length_buffer = [0u8; 4];
    stream.read_exact(&mut length_buffer).unwrap();
    let length = u32::from_be_bytes(length_buffer);

    if length == 0 {
        return Ok((0, vec![]));
    }
    let mut msg_type_buffer = [0u8];
    stream.read_exact(&mut msg_type_buffer).unwrap();
    let msg_type = msg_type_buffer[0];

    let mut payload = vec![0; (length - 1) as usize];
    stream.read_exact(&mut payload).unwrap();

    Ok((msg_type, payload))
}
