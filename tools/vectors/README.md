# JVM reference vectors

This standalone tool captures the Kotlin side of the port. It does not build or run Rust.
The fixtures are public test data. Never use their identities, credentials or random streams
outside tests. The dumper takes no key files, certificates or device inputs.

## Regenerate

Run from the cars repository root with Bash, Git, OpenSSH and passwordless SSH access to
`linux-host` (or substitute a Linux SSH host). The remote needs a JDK (tested on OpenJDK 25),
Python 3, Bash, tar, curl, unzip, sha256sum, diff, IPv6 loopback and outbound HTTPS. Allow
about 200 MiB of temporary disk and a 2 GiB compiler heap. No local JDK or Gradle is needed.

From a clean checkout, fetch the two pinned Git objects into temporary repositories. No
working trees or submodule initialization are required:

```bash
(
  set -e
  chair=$(mktemp -d)
  trap 'rm -rf -- "$chair"' EXIT
  git init -q "$chair"
  git -C "$chair" fetch --depth=1 https://github.com/NumberOneBot/ChairPlay.git f70368f9f1ea7046c436b772ba361d93dc86f9b7
  git init -q "$chair/upstream"
  git -C "$chair/upstream" fetch --depth=1 https://github.com/shihabal3amri/DiPlay.git 28d6002ba00320f0ba745212160b08759e4f60b9
  bash tools/vectors/capture.sh "$chair" linux-host
)
git diff --exit-code -- testdata/vectors
```

With the port's local reference checkout already present, the equivalent command is:

```bash
bash tools/vectors/capture.sh .specs/ref/ChairPlay linux-host
```

`capture.sh` exports only selected source paths from the pinned commits and uploads them
with the dumper to an isolated `mktemp` directory. `generate.sh` verifies SHA-256 pins for
Kotlin 2.2.10, BouncyCastle 1.79, Gson, kXML and Apple's HomeKit ADK test source. It compiles
one JVM module, runs two fresh JVMs, compares their output directories byte for byte and
validates the JSON and framed XML. Only then are the 15 files copied to `testdata/vectors/`.
The SSH exit trap removes the remote directory, including the compiler and all jars.

## What is captured

`prepare.py` replaces DiPlay identification with ChairPlay's implementation and applies the
Gradle patches for the in-memory MFi loader and lane limits. It keeps the USB exception type
without the USB host implementation. ChairPlay's Android shims plus two small compile-time
adapters (`Xml.kt`, `TcpLiveness.kt`) satisfy platform dependencies. Only scratch copies are
modified. The `bplist` default `/info` vector uses DiPlay's original `AirPlayInfoPlist.build`.

Each file has `source` and `cases`. Each case has `name`, `inputs`, `outputs` and `random`.
Bytes are lowercase hex without separators. Text, numbers and booleans retain their JSON
types. `random` is the exact byte stream for the Rust side's `FixedRandom`, empty when
unused. To allow reflective replacement on modern JVMs, the copied `AirPlayCrypto` and
`Srp6a` random fields are changed from private `val` to private `var`. Both point to one
recording `SecureRandom` per case. Auxiliary `*_random` inputs are separate streams for
test identities, the controller or the fake authenticator, not part of the responder stream.

- `crypto`: X25519 draws local then peer private bytes, before clamping. The Ed25519 case
  also verifies a modified message. Hash, AES, HKDF and both nonce styles use fixed inputs.
- `srp`: `random` is salt followed by private `b`. The CarPlay case replays the setup exchange
  via the internal `Srp6aSession` constructor. The second case checks DiPlay's `B`, `K` and
  `M2` against Apple's published SRP-3072/SHA-512 values; its `reference` names the source.
- `pair_setup`, `pair_verify`, `auth_setup`: replay odd numbered messages in order and compare
  the even numbered responses. Read/write keys are accessory-relative. The controller verifies
  both accessory signatures. The fake MFi v2/v3 authenticator returns a test marker with a
  throwaway P-256 public point and a fixed deterministic signature, not a real certificate or
  a valid signature of the challenge. The dumper checks the actual challenge and unseals the reply.
- `tlv8`, `rtsp`, `control_cipher`: preserve item order. Control `split_ends` are exclusive
  byte offsets in concatenated `frames`. Prepend the previous `rest` before decrypting each
  slice. `reverse_frames` starts at counter zero in the opposite direction and spans two frames.
- `bplist`, `lockdown`: preserve dictionary insertion order when reading JSON. `data_hex`
  wraps binary values and `uint` wraps a decimal unsigned integer. The Kotlin decoder reads
  the high-bit integer as a signed Long. SETUP dictionaries use fixed ports. Lockdown uses
  placeholder bytes for record fields and `LockdownPlistChannel.send` on a memory stream;
  `frame` includes the length prefix and `xml` does not.
- `screen`, `audio`, `microphone`: screen headers authenticate the frame; audio packets are
  passed through `AudioStream` on IPv6 loopback. Microphone outputs include advanced counters.
  Signed Kotlin `Int` timestamps and samples represent the corresponding 32-bit wire patterns.
- `iap2`: frames include the CSM header. For `link_loopback`, use `times_millis` in order:
  start, feed the emitted marker, feed SYN, feed ACK, send the control body, feed the emitted
  control packet. Drain output after each operation and check the final control event.

## `/info` transcript replay

The same `capture.sh` command generates `info.json` with Kotlin 2.2.10 and the pinned
DiPlay `BplistCodec`. `prepare.py` reads the effective `AirPlayConfig` inputs recorded
by ChairPlay's `AirPlayInfoTranscriptTest` in `testdata/airplay/info-transcript.txt`.
It applies ChairPlay's per-view safe area and icon visibility patches to a scratch copy
of DiPlay's Kotlin builder. `Info.kt` encodes the complete response for each case.

Both Kotlin and Rust load the same tracked synthetic 1x1 PNG at
`testdata/airplay/info-icon.png` in place of the transcript's 192x192 ChairPlay icon.
Handwriting and keyboard HID are disabled for every case, so the extra HID devices
and handwriting display-feature bit are absent. Spatial audio stays disabled, as
recorded in the original. The original digest values therefore differ from this capture.

The fixture covers all 19 startup scenarios and the edited-file reconnect. The original
test records identical startup and reconnect output for each of those 19 startups.
Five startup cases advertise the cluster, covering map, turn card, HUD settings,
custom and clamped view areas, display-wide margins, and per-view safe areas. The edited-file
reconnect advertises the new 1024x600 main display and 1440x540 turn-card cluster under
the original name `First`. The replay runs at the `AirPlayConfig` boundary. ChairPlay's
desktop settings reload, window and HUD rendering, and enabled handwriting or spatial
audio are outside its coverage.
