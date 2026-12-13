//! Extração de texto mínima para os testes do PDF do laudo: lê os objetos, descomprime os
//! fluxos, monta o mapa CID → Unicode de cada fonte (`/ToUnicode`) e decodifica os operadores
//! `Tj` e `TJ` de cada página com a fonte ativa (`Tf`). Cobre o que o renderizador do motor
//! escreve, não PDFs arbitrários.

use std::collections::BTreeMap;
use std::io::Read;

struct Object {
    dictionary: String,
    stream: Option<Vec<u8>>,
}

/// Separa os delimitadores da sintaxe compacta (`/Type/Page<<...>>`) para dividir por espaço.
fn spaced(text: &str) -> String {
    text.replace("<<", " \u{1} ")
        .replace(">>", " \u{2} ")
        .replace('/', " /")
        .replace('<', " < ")
        .replace('>', " > ")
        .replace('[', " [ ")
        .replace(']', " ] ")
        .replace('\u{1}', "<<")
        .replace('\u{2}', ">>")
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + from)
}

/// Os objetos indiretos `N 0 obj ... endobj`, com o fluxo já descomprimido.
fn objects(pdf: &[u8]) -> BTreeMap<u32, Object> {
    let mut objects = BTreeMap::new();
    let mut cursor = 0;
    while let Some(at) = find(pdf, b" 0 obj", cursor) {
        let digits_start =
            pdf[..at].iter().rposition(|byte| !byte.is_ascii_digit()).map_or(0, |p| p + 1);
        let id: u32 = std::str::from_utf8(&pdf[digits_start..at]).unwrap().parse().unwrap();
        let body_start = at + b" 0 obj".len();
        let end = find(pdf, b"endobj", body_start).expect("endobj");
        let body = &pdf[body_start..end];
        let object = match find(body, b"stream", 0) {
            Some(stream_at) if !body[..stream_at].ends_with(b"end") => {
                let dictionary = spaced(&String::from_utf8_lossy(&body[..stream_at]));
                let mut data_start = stream_at + b"stream".len();
                if body[data_start] == b'\r' {
                    data_start += 1;
                }
                data_start += 1;
                let data_end = find(body, b"endstream", data_start).expect("endstream");
                let mut data = body[data_start..data_end].to_vec();
                if dictionary.contains("/FlateDecode") {
                    let mut inflated = Vec::new();
                    flate2::read::ZlibDecoder::new(data.as_slice())
                        .read_to_end(&mut inflated)
                        .expect("fluxo FlateDecode");
                    data = inflated;
                }
                Object { dictionary, stream: Some(data) }
            }
            _ => Object { dictionary: spaced(&String::from_utf8_lossy(body)), stream: None },
        };
        objects.insert(id, object);
        cursor = end;
    }
    objects
}

/// O número do objeto referido logo depois de `key` (`/Key N 0 R`).
fn reference(dictionary: &str, key: &str) -> Option<u32> {
    let at = dictionary.find(key)? + key.len();
    dictionary[at..].split_whitespace().next()?.parse().ok()
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<u8> = hex.bytes().filter(u8::is_ascii_hexdigit).collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> =
        bytes.chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect();
    String::from_utf16_lossy(&units)
}

/// `beginbfchar` e `beginbfrange` de uma CMap ToUnicode.
fn to_unicode(cmap: &str) -> BTreeMap<u32, String> {
    let mut map = BTreeMap::new();
    let hexes = |line: &str| -> Vec<Vec<u8>> {
        line.split('<').skip(1).map(|part| hex_bytes(part.split('>').next().unwrap())).collect()
    };
    let code = |bytes: &[u8]| bytes.iter().fold(0u32, |acc, byte| acc << 8 | u32::from(*byte));
    let mut section = "";
    for line in cmap.lines() {
        let line = line.trim();
        if line.ends_with("beginbfchar") {
            section = "char";
        } else if line.ends_with("beginbfrange") {
            section = "range";
        } else if line.starts_with("end") {
            section = "";
        } else if section == "char" {
            let parts = hexes(line);
            if parts.len() == 2 {
                map.insert(code(&parts[0]), utf16(&parts[1]));
            }
        } else if section == "range" {
            let parts = hexes(line);
            if parts.len() == 3 {
                let (low, high) = (code(&parts[0]), code(&parts[1]));
                let start = utf16(&parts[2]);
                let mut units: Vec<u16> = start.encode_utf16().collect();
                for cid in low..=high {
                    map.insert(cid, String::from_utf16_lossy(&units));
                    *units.last_mut().unwrap() += 1;
                }
            }
        }
    }
    map
}

enum Token {
    Name(String),
    String(Vec<u8>),
    Number,
    Operator(String),
}

/// Léxico do fluxo de conteúdo: nomes, cadeias literais e hexadecimais, números e operadores.
fn lex(content: &[u8]) -> Vec<Token> {
    let delimiter = |byte: u8| b"()<>[]{}/% \t\r\n\x0c\0".contains(&byte);
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < content.len() {
        match content[at] {
            byte if byte.is_ascii_whitespace() || byte == b'[' || byte == b']' => at += 1,
            b'/' => {
                let end = (at + 1..content.len())
                    .find(|&i| delimiter(content[i]))
                    .unwrap_or(content.len());
                tokens
                    .push(Token::Name(String::from_utf8_lossy(&content[at + 1..end]).into_owned()));
                at = end;
            }
            b'<' => {
                let end = at + content[at..].iter().position(|&byte| byte == b'>').expect(">");
                tokens.push(Token::String(hex_bytes(&String::from_utf8_lossy(
                    &content[at + 1..end],
                ))));
                at = end + 1;
            }
            b'(' => {
                let mut bytes = Vec::new();
                let mut depth = 1;
                at += 1;
                while depth > 0 {
                    let byte = content[at];
                    at += 1;
                    match byte {
                        b'\\' => {
                            let escaped = content[at];
                            at += 1;
                            match escaped {
                                b'n' => bytes.push(b'\n'),
                                b'r' => bytes.push(b'\r'),
                                b't' => bytes.push(b'\t'),
                                b'b' => bytes.push(0x08),
                                b'f' => bytes.push(0x0c),
                                b'0'..=b'7' => {
                                    let mut value = u32::from(escaped - b'0');
                                    for _ in 0..2 {
                                        match content[at] {
                                            digit @ b'0'..=b'7' => {
                                                value = value * 8 + u32::from(digit - b'0');
                                                at += 1;
                                            }
                                            _ => break,
                                        }
                                    }
                                    bytes.push(value as u8);
                                }
                                b'\r' | b'\n' => {}
                                other => bytes.push(other),
                            }
                        }
                        b'(' => {
                            depth += 1;
                            bytes.push(byte);
                        }
                        b')' => {
                            depth -= 1;
                            if depth > 0 {
                                bytes.push(byte);
                            }
                        }
                        other => bytes.push(other),
                    }
                }
                tokens.push(Token::String(bytes));
            }
            _ => {
                let end =
                    (at..content.len()).find(|&i| delimiter(content[i])).unwrap_or(content.len());
                let word = String::from_utf8_lossy(&content[at..end.max(at + 1)]).into_owned();
                at = end.max(at + 1);
                if word.parse::<f64>().is_ok() {
                    tokens.push(Token::Number);
                } else {
                    tokens.push(Token::Operator(word));
                }
            }
        }
    }
    tokens
}

/// Texto de cada página, na ordem dos operadores de texto.
pub fn extract_pages(pdf: &[u8]) -> Vec<String> {
    let objects = objects(pdf);
    let resolve = |dictionary: &str, key: &str| -> String {
        // `/Key N 0 R` ou dicionário direto `/Key << ... >>`.
        match reference(dictionary, key) {
            Some(id) => objects[&id].dictionary.clone(),
            None => dictionary[dictionary.find(key).map_or(0, |at| at + key.len())..].to_string(),
        }
    };
    let mut pages = Vec::new();
    for object in objects.values() {
        let dictionary = &object.dictionary;
        let tokens: Vec<&str> = dictionary.split_whitespace().collect();
        if !tokens.windows(2).any(|pair| pair == ["/Type", "/Page"]) {
            continue;
        }
        let resources = resolve(dictionary, "/Resources");
        let fonts_dictionary = resolve(&resources, "/Font");
        let fonts_dictionary =
            &fonts_dictionary[..fonts_dictionary.find(">>").unwrap_or(fonts_dictionary.len())];
        let mut fonts = BTreeMap::new();
        let mut words = fonts_dictionary.split_whitespace().peekable();
        while let Some(word) = words.next() {
            if let Some(name) = word.strip_prefix('/') {
                let name = name.trim_start_matches("<<").to_string();
                if let Some(id) = words.peek().and_then(|next| next.parse::<u32>().ok()) {
                    let font = &objects[&id].dictionary;
                    let cmap_id = reference(font, "/ToUnicode").expect("ToUnicode");
                    let cmap = String::from_utf8_lossy(objects[&cmap_id].stream.as_ref().unwrap());
                    fonts.insert(name, to_unicode(&cmap));
                }
            }
        }
        let contents = reference(dictionary, "/Contents").expect("Contents");
        let mut text = String::new();
        let mut current: Option<&BTreeMap<u32, String>> = None;
        let mut operands: Vec<Token> = Vec::new();
        for token in lex(objects[&contents].stream.as_ref().unwrap()) {
            match token {
                Token::Operator(operator) if operator == "Tf" => {
                    current = operands.iter().rev().find_map(|operand| match operand {
                        Token::Name(name) => fonts.get(name),
                        _ => None,
                    });
                    operands.clear();
                }
                Token::Operator(operator) if operator == "Tj" || operator == "TJ" => {
                    let map = current.expect("fonte ativa");
                    for operand in &operands {
                        if let Token::String(bytes) = operand {
                            for pair in bytes.chunks(2) {
                                let cid = u32::from(u16::from_be_bytes([pair[0], pair[1]]));
                                text.push_str(map.get(&cid).map_or("\u{FFFD}", String::as_str));
                            }
                        }
                    }
                    text.push('\n');
                    operands.clear();
                }
                Token::Operator(_) => operands.clear(),
                operand => operands.push(operand),
            }
        }
        pages.push(text);
    }
    pages
}

#[test]
fn extrai_o_texto_de_um_pdf_do_motor() {
    let assembly = aimob_engine::parse_report_assembly(&serde_json::json!({
        "title": "Título <com> acentuação"
    }))
    .unwrap();
    let pdf = aimob_engine::render_pdf(&assembly).unwrap();
    let pages = extract_pages(&pdf);
    assert_eq!(pages.len(), 1);
    assert!(pages[0].contains("Título <com> acentuação"), "{}", pages[0]);
    assert!(pages[0].contains("1 / 1"));
}
