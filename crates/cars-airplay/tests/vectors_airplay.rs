// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay) and ChairPlay (AirPlayInfoTranscriptTest.kt).

#![allow(clippy::unwrap_used)]

#[allow(dead_code)]
#[path = "../../cars-plist/tests/vectors_json.rs"]
mod vectors_json;

use std::collections::{HashMap, HashSet};
use std::net::{Ipv6Addr, SocketAddr};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use cars_airplay::audio_stream::{AudioStream, AudioStreamListener};
use cars_airplay::auth_setup::MfiSapAuthSetup;
use cars_airplay::control_cipher::ControlCipher;
use cars_airplay::microphone::{MicrophoneCounters, MicrophonePacketizer};
use cars_airplay::pairing::pair_setup::PairSetup;
use cars_airplay::pairing::pair_verify::PairVerify;
use cars_airplay::pairing::srp6a::Srp6a;
use cars_airplay::pairing::tlv8::{TYPE_ENCRYPTED_DATA, TYPE_PUBLIC_KEY, Tlv8Codec, Tlv8Map};
use cars_airplay::rtsp::{HeaderMap, Response, RtspMessage};
use cars_airplay::screen_stream::ScreenCodec;
use cars_airplay::{
    AirPlayConfig, AirPlayDisplayConfig, AirPlayError, AirPlayIdentity, AirPlayInfoPlist, AirPlayInsets,
    AirPlayViewArea, PairingStore,
};
use cars_core::bytes::to_hex_string;
use cars_core::net::{NetStack, OsNetStack};
use cars_core::no_diag;
use cars_crypto::{
    FixedRandom, chacha_open, chacha_seal, ed25519_generate, hkdf_sha512, nonce_label, nonce64, sha256,
    x25519_generate, x25519_shared,
};
use cars_mfi::{MfiAuthenticator, MfiError};
use cars_plist::{Value, bplist};
use vectors_json::Json;

macro_rules! vectors {
    ($file:literal, |$case:ident, $inputs:ident, $outputs:ident, $rng:ident| $body:block) => {
        for $case in Json::cases(include_str!(concat!("../../../testdata/vectors/", $file, ".json"))) {
            let $inputs = $case.field("inputs");
            let $outputs = $case.field("outputs");
            let $rng = Arc::new(FixedRandom::new($case.field("random").hex()));
            $body
            assert_eq!($rng.remaining(), 0, "{}", $case.field("name").text());
        }
    };
}

#[test]
fn srp_vectors() {
    vectors!("srp", |case, inputs, _outputs, rng| {
        let salt = inputs.field("salt").hex();
        let private = inputs.field("b").hex();
        assert_eq!(case.field("random").hex(), [&salt[..], &private].concat());
        let session = Srp6a::start(
            inputs.field("username").text(),
            inputs.field("password").text(),
            rng.as_ref(),
        );
        assert_eq!(session.salt, salt);
        case.assert_bytes("B", &session.public_key);
        let verified = session
            .verify(&inputs.field("A").hex(), &inputs.field("M1").hex())
            .unwrap();
        case.assert_bytes("K", &verified.session_key);
        case.assert_bytes("M2", &verified.server_proof);
    });
}

#[test]
fn tlv8_vectors() {
    vectors!("tlv8", |case, inputs, outputs, _rng| {
        let items: Vec<(u8, Vec<u8>)> = inputs
            .field("items")
            .array()
            .iter()
            .map(|item| (item.field("type").int(), item.field("value").hex()))
            .collect();
        let items: Vec<_> = items.iter().map(|(kind, value)| (*kind, value.as_slice())).collect();
        case.assert_bytes("encoded", &Tlv8Codec::encode(&items));
        let decoded: Tlv8Map = outputs
            .field("decoded")
            .object()
            .iter()
            .map(|(kind, value)| (kind.parse().unwrap(), value.hex()))
            .collect();
        assert_eq!(
            Tlv8Codec::decode(&outputs.field("encoded").hex()),
            decoded,
            "{}",
            case.field("name").text()
        );
    });
}

fn headers(json: &Json<'_>) -> HeaderMap {
    json.object()
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.text().to_owned()))
        .collect()
}

#[test]
fn rtsp_vectors() {
    vectors!("rtsp", |case, inputs, outputs, _rng| {
        let parsed = RtspMessage::parse_messages(&inputs.field("buffer").hex()).unwrap();
        case.assert_bytes("rest", &parsed.rest);
        let expected = outputs.field("messages").array();
        let responses = inputs.field("responses").array();
        let encoded = outputs.field("encoded").array();
        assert_eq!(parsed.messages.len(), expected.len());
        assert_eq!(parsed.messages.len(), responses.len());
        assert_eq!(parsed.messages.len(), encoded.len());

        for (((message, expected), response), encoded) in
            parsed.messages.iter().zip(expected).zip(responses).zip(encoded)
        {
            assert_eq!(message.method, expected.field("method").text());
            assert_eq!(message.path, expected.field("path").text());
            assert_eq!(message.protocol, expected.field("protocol").text());
            let mut actual = message.headers.iter().collect::<Vec<_>>();
            actual.sort_unstable();
            let expected_headers = headers(expected.field("headers"));
            let mut expected_fields = expected_headers.iter().collect::<Vec<_>>();
            expected_fields.sort_unstable();
            assert_eq!(actual, expected_fields);
            assert_eq!(message.body, expected.field("body").hex());
            let response = Response {
                status: response.get("status").map(Json::int),
                headers: headers(response.field("headers")),
                body: response.field("body").hex(),
                ..Response::default()
            };
            assert_eq!(RtspMessage::build_response(message, &response), encoded.hex());
        }
    });
}

#[test]
fn control_cipher_vectors() {
    vectors!("control_cipher", |case, inputs, outputs, _rng| {
        let read_key = inputs.field("read_key").hex();
        let write_key = inputs.field("write_key").hex();
        let plaintexts = inputs.field("plaintexts").array();
        let frames = outputs.field("frames").array();
        let mut writer = ControlCipher::new(read_key.clone(), write_key.clone());
        assert_eq!(plaintexts.len(), frames.len());
        for (plaintext, frame) in plaintexts.iter().zip(frames) {
            assert_eq!(writer.encrypt(&plaintext.hex()), frame.hex());
        }

        let wire = frames.iter().flat_map(Json::hex).collect::<Vec<_>>();
        let mut reader = ControlCipher::new(write_key, read_key);
        let split_ends = inputs.field("split_ends").array();
        let reads = outputs.field("reads").array();
        assert_eq!(split_ends.len(), reads.len());
        let mut offset = 0;
        let mut rest = Vec::new();
        for (end, expected) in split_ends.iter().zip(reads) {
            let end: usize = end.int();
            rest.extend_from_slice(&wire[offset..end]);
            let result = reader.decrypt(&rest).unwrap();
            assert_eq!(result.data, expected.field("data").hex());
            assert_eq!(result.rest, expected.field("rest").hex());
            rest = result.rest;
            offset = end;
        }
        assert_eq!(offset, wire.len());
        assert!(rest.is_empty());

        let reverse_plaintext = inputs.field("reverse_plaintext").hex();
        case.assert_bytes("reverse_frames", &reader.encrypt(&reverse_plaintext));
        let reverse = writer.decrypt(&outputs.field("reverse_frames").hex()).unwrap();
        assert_eq!(reverse.data, reverse_plaintext);
        assert!(reverse.rest.is_empty());
    });
}

fn accessory_identity(inputs: &Json<'_>) -> AirPlayIdentity {
    let random = FixedRandom::new(inputs.field("identity_random").hex());
    let accessory = ed25519_generate(&random);
    let controller = ed25519_generate(&random);
    assert_eq!(random.remaining(), 0);
    assert_eq!(
        accessory.private_key.as_slice(),
        inputs.field("accessory_private_key").hex()
    );
    assert_eq!(
        accessory.public_key.as_slice(),
        inputs.field("accessory_public_key").hex()
    );
    assert_eq!(
        controller.private_key.as_slice(),
        inputs.field("controller_private_key").hex()
    );
    assert_eq!(
        controller.public_key.as_slice(),
        inputs.field("controller_public_key").hex()
    );
    AirPlayIdentity {
        pairing_id: inputs.field("accessory_id").text().to_owned(),
        private_key: accessory.private_key,
        public_key: accessory.public_key,
    }
}

#[test]
fn pair_setup_vectors() {
    vectors!("pair_setup", |case, inputs, outputs, rng| {
        let store = Arc::new(PairingStore::new(None));
        let mut setup = PairSetup::new(accessory_identity(inputs), store.clone(), rng.clone());
        case.assert_bytes("m2", &setup.handle(&inputs.field("m1").hex()));
        case.assert_bytes("m4", &setup.handle(&inputs.field("m3").hex()));
        let m6 = setup.handle(&inputs.field("m5").hex());
        case.assert_bytes("m6", &m6);
        assert_eq!(setup.complete(), outputs.field("complete").bool());
        case.assert_bytes("stored_key", &store.get(inputs.field("controller_id").text()).unwrap());

        let key = hkdf_sha512(
            &outputs.field("session_key").hex(),
            b"Pair-Setup-Encrypt-Salt",
            b"Pair-Setup-Encrypt-Info",
            32,
        );
        let fields = Tlv8Codec::decode(&m6);
        let reply = chacha_open(&key, &nonce_label("PS-Msg06"), &fields[&TYPE_ENCRYPTED_DATA], &[]).unwrap();
        assert_eq!(
            Tlv8Codec::decode(&reply)[&TYPE_PUBLIC_KEY],
            inputs.field("accessory_public_key").hex()
        );
    });
}

#[test]
fn pair_verify_vectors() {
    vectors!("pair_verify", |case, inputs, outputs, rng| {
        let controller_random = FixedRandom::new(inputs.field("controller_random").hex());
        let controller = x25519_generate(&controller_random);
        assert_eq!(controller_random.remaining(), 0);
        let m1 = inputs.field("m1").hex();
        assert_eq!(Tlv8Codec::decode(&m1)[&TYPE_PUBLIC_KEY], controller.public_key);

        let store = Arc::new(PairingStore::new(None));
        store.save(
            inputs.field("controller_id").text(),
            &inputs.field("controller_public_key").hex(),
        );
        let mut verify = PairVerify::new(accessory_identity(inputs), store, rng.clone());
        case.assert_bytes("m2", &verify.handle(&m1));
        case.assert_bytes("m4", &verify.handle(&inputs.field("m3").hex()));

        assert!(verify.is_verified());
        assert_eq!(
            verify.verified_controller_id(),
            Some(outputs.field("controller_id").text())
        );
        let keys = verify.control_keys().unwrap();
        case.assert_bytes("read_key", &keys.read_key);
        case.assert_bytes("write_key", &keys.write_key);
        case.assert_bytes("shared", verify.shared().unwrap());
    });
}

struct SyntheticAuthenticator {
    protocol_major: u8,
    certificate: Vec<u8>,
    signature: Vec<u8>,
    challenge: Vec<u8>,
}

impl MfiAuthenticator for SyntheticAuthenticator {
    fn protocol_major(&self) -> Result<u8, MfiError> {
        Ok(self.protocol_major)
    }

    fn read_certificate(&self, maximum_output_length: usize) -> Result<Vec<u8>, MfiError> {
        assert!(self.certificate.len() <= maximum_output_length);
        Ok(self.certificate.clone())
    }

    fn sign_challenge(&self, challenge: &[u8]) -> Result<Vec<u8>, MfiError> {
        assert_eq!(challenge, self.challenge);
        Ok(self.signature.clone())
    }
}

#[test]
fn auth_setup_vectors() {
    vectors!("auth_setup", |case, inputs, outputs, rng| {
        let authenticator = SyntheticAuthenticator {
            protocol_major: inputs.field("protocol_major").int(),
            certificate: inputs.field("certificate").hex(),
            signature: inputs.field("signature").hex(),
            challenge: outputs.field("challenge").hex(),
        };
        let controller_random = FixedRandom::new(inputs.field("controller_random").hex());
        let controller = x25519_generate(&controller_random);
        assert_eq!(controller_random.remaining(), 0);
        let request = inputs.field("m1").hex();
        assert_eq!(request[1..], controller.public_key);

        let response = MfiSapAuthSetup::handle(&request, &authenticator, rng.as_ref())
            .unwrap()
            .unwrap();
        case.assert_bytes("m2", &response);
        let responder = response.first_chunk::<32>().unwrap();
        case.assert_bytes("shared", &x25519_shared(&controller.private_key, responder));
    });
}

#[test]
fn screen_vectors() {
    vectors!("screen", |case, inputs, outputs, _rng| {
        let key = inputs.field("key").hex();
        let header = inputs.field("header").hex();
        let counter = inputs.field("counter").int();
        let plaintext = inputs.field("plaintext").hex();
        case.assert_bytes("sealed", &chacha_seal(&key, &nonce64(counter), &plaintext, &header));
        let mut opened = ScreenCodec::decrypt_frame(&key, counter, &header, &outputs.field("sealed").hex()).unwrap();
        assert_eq!(opened, plaintext);
        ScreenCodec::length_prefixed_to_annex_b(&mut opened);
        case.assert_bytes("annex_b", &opened);
        assert_eq!(ScreenCodec::sender_nanos(&header), outputs.field("sender_nanos").int());
    });
}

struct ReceivedAudio {
    wire: Vec<u8>,
    rtp: Option<Vec<u8>>,
    sample: Option<u32>,
    error: Option<String>,
}

struct AudioListener(mpsc::Sender<ReceivedAudio>);

impl AudioStreamListener for AudioListener {
    fn on_packet(&self, wire: &[u8], rtp: Option<&[u8]>, sample: Option<u32>, error: Option<&AirPlayError>) {
        let _ = self.0.send(ReceivedAudio {
            wire: wire.to_vec(),
            rtp: rtp.map(<[u8]>::to_vec),
            sample,
            error: error.map(ToString::to_string),
        });
    }
}

#[test]
fn audio_vectors() {
    vectors!("audio", |case, inputs, outputs, _rng| {
        let key = inputs.field("key").hex();
        let header = inputs.field("header").hex();
        let nonce = nonce64(inputs.field("counter").int());
        let sealed = chacha_seal(&key, &nonce, &inputs.field("payload").hex(), &header[4..]);
        case.assert_bytes("packet", &[header.as_slice(), &sealed, &nonce[4..]].concat());

        let net = Arc::new(OsNetStack::new());
        let stream = AudioStream::new(net.clone(), key, 100, no_diag());
        let (sender, receiver) = mpsc::channel();
        let (port, _) = stream.listen(Arc::new(AudioListener(sender))).unwrap();
        let socket = net.udp_bind(SocketAddr::from((Ipv6Addr::LOCALHOST, 0))).unwrap();
        let wire = outputs.field("packet").hex();
        assert_eq!(
            socket
                .send_to(&wire, SocketAddr::from((Ipv6Addr::LOCALHOST, port)))
                .unwrap(),
            wire.len()
        );
        let packet = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(packet.wire, wire);
        assert_eq!(packet.error, None);
        case.assert_bytes("rtp", &packet.rtp.unwrap());
        assert_eq!(
            packet.sample,
            Some(outputs.field("sample").int::<i32>().cast_unsigned())
        );
    });
}

fn microphone_counters(json: &Json<'_>) -> MicrophoneCounters {
    MicrophoneCounters {
        sequence: json.field("sequence").int(),
        timestamp: json.field("timestamp").int::<i32>().cast_unsigned(),
        nonce: json.field("nonce").int(),
    }
}

#[test]
fn microphone_vectors() {
    vectors!("microphone", |case, inputs, outputs, _rng| {
        let wire = MicrophonePacketizer::to_wire_pcm(&inputs.field("pcm_le").hex());
        case.assert_bytes("wire_pcm", &wire);
        let mut counters = microphone_counters(inputs.field("counters"));
        let packet = MicrophonePacketizer::seal_packet(
            &inputs.field("key").hex(),
            inputs.field("payload_type").int(),
            &mut counters,
            &wire,
            inputs.field("samples").int(),
        )
        .unwrap();
        case.assert_bytes("packet", &packet);
        assert_eq!(counters, microphone_counters(outputs.field("counters")));
    });
}

#[test]
fn default_info_matches_the_unpatched_jvm_vector_with_the_chairplay_icon_flag() {
    let cases = Json::cases(include_str!("../../../testdata/vectors/bplist.json"));
    let case = cases
        .iter()
        .find(|case| case.field("name").text() == "default_info")
        .unwrap();
    let config = case.field("inputs").field("config");
    let main = config.field("main");
    let config = AirPlayConfig::new(
        config.field("deviceName").text(),
        config.field("deviceId").text(),
        config.field("btMac").text(),
        config.field("sourceVersion").text(),
        AirPlayDisplayConfig::new(main.field("widthPixels").int(), main.field("heightPixels").int()),
    );

    let mut info = AirPlayInfoPlist::build(&config);
    // The checked-in DiPlay vector predates ChairPlay's empty-icon patch.
    assert_eq!(info.shift_remove("oemIconVisible"), Some(Value::Bool(false)));
    case.assert_bytes("encoded", &bplist::encode(&Value::Dict(info)).unwrap());
}

fn compact_display_value(value: &Value) -> String {
    match value {
        Value::Bool(value) => format!("Boolean {value}"),
        Value::Int(value) => format!("Int {value}"),
        Value::UInt(value) => format!("Int {value}"),
        Value::String(value) => format!("\"{value}\""),
        Value::Dict(fields) => {
            let fields: Vec<_> = fields
                .iter()
                .map(|(key, value)| format!("{key}={}", compact_display_value(value)))
                .collect();
            format!("{{{}}}", fields.join(", "))
        }
        _ => panic!("unexpected display plist value {value:?}"),
    }
}

fn display_lines(info: &Value) -> String {
    let mut lines = Vec::new();
    for display in info.get("displays").unwrap().as_array().unwrap() {
        lines.push("  display".to_owned());
        for (field, value) in display.as_dict().unwrap() {
            if let Value::Array(items) = value {
                lines.push(format!("    {field}:"));
                lines.extend(
                    items
                        .iter()
                        .map(|item| format!("      {}", compact_display_value(item))),
                );
            } else {
                lines.push(format!("    {field}: {}", compact_display_value(value)));
            }
        }
    }
    lines.join("\n")
}

fn transcript_config(scenario: &str) -> AirPlayConfig {
    let mut main = AirPlayDisplayConfig::new(1280, 720).with_corner_masks(Some(true));
    main.primary_input_device = 3;
    main.features = Some(2);

    let mac = "9E:72:EA:0C:F4:95";
    let names_and_codecs = scenario == "codecs, audio, keyboard, names";
    let mut config = AirPlayConfig::new(
        if names_and_codecs {
            "Гараж CarPlay"
        } else {
            "ChairPlay"
        },
        mac,
        mac,
        "950.7.1",
        main,
    );
    config.oem_label = if names_and_codecs { "Garage" } else { "ChairPlay" }.to_owned();
    config.hevc = !names_and_codecs;
    config.microphone = true;
    config.main_buffered_audio = !names_and_codecs;

    let main = &mut config.main;
    match scenario {
        "defaults"
        | "touch off, dock auto"
        | "window apart"
        | "altscreen off with its areas set"
        | "codecs, audio, keyboard, names" => {}
        "800x480, safe insets, dock driver" => {
            main.width_pixels = 800;
            main.height_pixels = 480;
            main.safe_area = Some(AirPlayInsets {
                top: 10,
                bottom: 20,
                left: 40,
                right: 0,
            });
            main.main_display_disable_safe_area = false;
            main.view_areas = Some(vec![AirPlayViewArea {
                dock_edge: Some(AirPlayInfoPlist::DOCK_EDGE_DRIVER_SIDE),
                ..AirPlayViewArea::new(800, 480)
            }]);
        }
        "rounded corners" => {
            *main = main.clone().with_corner_masks(None);
        }
        "rounded corners, a safe area drawn inside" => {
            *main = main.clone().with_corner_masks(None);
            main.safe_area = Some(AirPlayInsets {
                left: 60,
                ..AirPlayInsets::default()
            });
            main.safe_area_draw_outside = Some(false);
        }
        "square corners with a safe area" => {
            main.safe_area = Some(AirPlayInsets {
                top: 30,
                right: 12,
                ..AirPlayInsets::default()
            });
            main.main_display_disable_safe_area = false;
        }
        "dock bottom, swipe, right-hand drive" => {
            main.primary_input_device = 1;
            main.features = Some(10);
            main.view_areas = Some(vec![AirPlayViewArea {
                dock_edge: Some(AirPlayInfoPlist::DOCK_EDGE_BOTTOM),
                ..AirPlayViewArea::new(1280, 720)
            }]);
            config.right_hand_drive = true;
        }
        "tap" => {
            main.primary_input_device = 1;
            main.features = Some(6);
        }
        "size from ppi, 30 fps" => {
            main.width_pixels = 1920;
            main.height_pixels = 1080;
            main.width_physical_mm = Some(305);
            main.height_physical_mm = Some(171);
            main.fps = 30;
        }
        "physical size" => {
            main.width_physical_mm = Some(250);
            main.height_physical_mm = Some(120);
        }
        "physical width" => {
            main.width_physical_mm = Some(300);
        }
        _ => panic!("unhandled /info transcript scenario {scenario:?}"),
    }
    config
}

#[test]
fn info_display_transcript_without_keyboard_or_cluster() {
    let transcript = include_str!("../../../testdata/airplay/info-transcript.txt");
    let mut hashes = HashMap::new();
    let mut tested = 0;
    for section in transcript.split("## ").skip(1) {
        let (scenario, body) = section.split_once('\n').unwrap();
        if !body.lines().next().unwrap().contains("cluster=null") {
            continue;
        }
        let (head, display) = body.split_once("\n  display\n").unwrap();
        let recorded_hash = head.lines().find_map(|line| line.strip_prefix("  /info ")).unwrap();
        let (fields, _) = display.split_once("\nairPlayNow as airPlay").unwrap();
        let expected = fields
            .lines()
            .map(|line| {
                // ChairPlay ORs the handwriting bit into the display features as a Kotlin Long.
                if let Some(bits) = line.strip_prefix("    features: Long ") {
                    let bits: u64 = bits.parse().unwrap();
                    assert_ne!(bits & 0x10, 0);
                    format!("    features: Int {}", bits & !0x10)
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");

        let info = Value::Dict(AirPlayInfoPlist::build(&transcript_config(scenario)));
        let wire = bplist::encode(&info).unwrap();
        let decoded = bplist::decode(&wire).unwrap();
        assert_eq!(display_lines(&decoded), format!("  display\n{expected}"), "{scenario}");
        // The stock icon changes the hash, but cases producing the same bytes must still agree.
        let hash = to_hex_string(&sha256(&[&wire])[..8]);
        assert_eq!(
            hashes.entry(recorded_hash).or_insert_with(|| hash.clone()),
            &hash,
            "{scenario}"
        );
        tested += 1;
    }
    assert_eq!(tested, 14);
    assert_eq!(hashes.values().collect::<HashSet<_>>().len(), hashes.len());
}
