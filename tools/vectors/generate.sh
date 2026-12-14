#!/usr/bin/env bash
set -euo pipefail
maven=https://repo.maven.apache.org/maven2
fetch() {
    if [[ ! -f $1 ]]; then curl -fsSL --retry 3 -o "$1" "$3"; fi
    echo "$2  $1" | sha256sum -c -
}
fetch compiler.zip 302d1d8e671e5c3207e6ed62ff11fb555462a628e22a1158254dcaaf7e7394bc \
    https://github.com/JetBrains/kotlin/releases/download/v2.2.10/kotlin-compiler-2.2.10.zip
fetch bc.jar 0d81ecc3124536b539bce9aa3fe9621b7f84c9cee371b635a5b31c78b79ab1da \
    "$maven/org/bouncycastle/bcprov-jdk18on/1.79/bcprov-jdk18on-1.79.jar"
fetch xml.jar f264dd9f79a1fde10ce5ecc53221eff24be4c9331c830b7d52f2f08a7b633de2 \
    "$maven/net/sf/kxml/kxml2/2.3.0/kxml2-2.3.0.jar"
fetch gson.jar 57928d6e5a6edeb2abd3770a8f95ba44dce45f3b23b7a9dc2b309c581552a78b \
    "$maven/com/google/code/gson/gson/2.11.0/gson-2.11.0.jar"
fetch HAPCryptoTest.c 5718236dfacc521f575a4f196b20db1f3b7df65daebec915d9d22ca43fcf998c \
    https://raw.githubusercontent.com/apple/HomeKitADK/fb201f98f5fdc7fef6a455054f08b59cca5d1ec8/Tests/HAPCryptoTest.c
unzip -qo compiler.zip
python3 prepare.py
classpath=bc.jar:xml.jar:gson.jar
kotlinc/bin/kotlinc -J-Xmx2g -cp "$classpath" core src/shim/kotlin ./*.kt -include-runtime -d vectors.jar
for directory in first second; do
    mkdir "$directory"
    java -cp "vectors.jar:$classpath" com.shilapi.xcertplay.airplay.VectorsKt "$directory"
done
diff -rq first second
python3 - <<'PY'
import json
import plistlib
from pathlib import Path

files = list(Path('first').glob('*.json'))
assert {path.stem for path in files} == set('''crypto srp tlv8 rtsp control_cipher pair_setup pair_verify
    auth_setup bplist screen audio microphone iap2 lockdown info'''.split())
for path in files:
    data = json.loads(path.read_text(encoding='utf-8'))
    assert 'DiPlay 28d6002' in data['source'] and data['cases'], path
    for case in data['cases']:
        assert case['inputs'] and case['outputs'], path
        bytes.fromhex(case['random'])
        if path.stem == 'info':
            info = plistlib.loads(bytes.fromhex(case['outputs']['encoded']))
            assert info['name'] == case['inputs']['config']['deviceName']
            assert info['oemIcons'][0]['imageData'] == Path('info-icon.png').read_bytes()
        if path.stem == 'lockdown':
            frame = bytes.fromhex(case['outputs']['frame'])
            assert int.from_bytes(frame[:4], 'big') == len(frame) - 4
            assert frame[4:].hex() == case['outputs']['xml']
            request = case['inputs']['request']
            for key, value in request.get('PairRecord', {}).items():
                if isinstance(value, dict):
                    request['PairRecord'][key] = bytes.fromhex(value['data_hex'])
            assert plistlib.loads(frame[4:]) == request
print('Validated 15 byte-identical vector sets')
PY
