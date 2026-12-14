import json
from pathlib import Path
import re
import shutil


def replace(path, old, new):
    source = Path('core') / path
    text = source.read_text()
    assert text.count(old) == 1, path
    source.write_text(text.replace(old, new))


def prepare_info():
    # Apply the wire-relevant ChairPlay patches with keyboard and spatial audio disabled.
    # Keep DiPlay's original builder for the existing default_info vector.
    airplay = Path('core/airplay')
    shutil.copy(airplay / 'AirPlayInfoPlist.kt', airplay / 'ChairPlayInfoPlist.kt')
    replace('airplay/ChairPlayInfoPlist.kt', 'object AirPlayInfoPlist {', 'object ChairPlayInfoPlist {')
    replace('airplay/ChairPlayInfoPlist.kt', 'val displaySafe = display.safeArea ?: AirPlayInsets()',
            'val displaySafe = area?.safeArea ?: display.safeArea ?: AirPlayInsets()')
    replace('airplay/ChairPlayInfoPlist.kt', '        if (config.icons.isNotEmpty()) {',
            '        if (config.icons.isEmpty()) info["oemIconVisible"] = false\n'
            '        if (config.icons.isNotEmpty()) {')
    replace('airplay/AirPlayConfig.kt', '    val dockEdge: Int? = null,\n)',
            '    val dockEdge: Int? = null,\n    val safeArea: AirPlayInsets? = null,\n)')

    # Convert the transcript's effective Kotlin data-class inputs into JSON.
    transcript = Path('info-transcript.txt').read_text(encoding='utf-8')
    strings = r'\b(deviceName|deviceId|btMac|sourceVersion|initialUrl|manufacturer|model|oemLabel)=([^,)]+)'
    cases = []
    for section in transcript.split('## ')[1:]:
        name, config_line, *details = section.splitlines()
        label, config = config_line.split(' ', 1)
        assert label in ('airPlay', 'airPlayNow'), name
        if label == 'airPlay':
            assert details[-1] == 'airPlayNow as airPlay', name
        config = re.sub(strings, lambda m: m[1] + '=' + (m[2] if m[2] == 'null' else json.dumps(m[2])), config)
        config = re.sub(r'AirPlay(?:Config|DisplayConfig|Insets|ViewArea)\(', '{', config)
        config = re.sub(r'([,{] *)(\w+)=', r'\1"\2":', config.replace(')', '}'))
        config = json.loads(config)
        assert config.pop('spatialAudio') is False and not config['icons'], name
        del config['keyboardInput']
        cases.append(dict(name=name, config=config))
    Path('info-configs.json').write_text(json.dumps(cases), encoding='utf-8')


prepare_info()

transport = Path('core/transport')
shutil.copy('src/main/kotlin/com/shilapi/xcertplay/transport/Iap2IdentificationClient.kt', transport)
(transport / 'Iap2UsbMuxHost.kt').unlink()
host = transport / 'IphoneUsbHost.kt'
exception = host.read_text().split('sealed class IphoneUsbException', 1)[1]
host.write_text('package com.shilapi.xcertplay.transport\nimport java.io.IOException\n'
                'sealed class IphoneUsbException' + exception)

replace('mfi/LocalMfiAuthenticationClient.kt',
        '            val certificate = readBounded(File(directory, "certificate.p7b"))\n', '')
replace('mfi/LocalMfiAuthenticationClient.kt',
        '            val encodedKey = readBounded(File(directory, "identity.pk8"))',
        '''            val certificate = readBounded(File(directory, "certificate.p7b"))
            return load(readBounded(File(directory, "identity.pk8")), certificate, onSignature)
        }

        fun load(encodedKey: ByteArray, certificate: ByteArray, onSignature: (Int) -> Unit): LocalMfiAuthenticationClient {''')
replace('iap2/catalog/Iap2Endpoint.kt',
        '                    field(4, "MaxAfterManeuverRoadNameLength", Iap2WireType.U16),',
        '''                    field(3, "MaxDestinationNameLength", Iap2WireType.U16),
                    field(4, "MaxAfterManeuverRoadNameLength", Iap2WireType.U16),
                    field(5, "MaxManeuverDescriptionLength", Iap2WireType.U16),''')
for filename in ('AirPlayCrypto', 'Srp6a'):
    replace(f'airplay/{filename}.kt', 'private val random = SecureRandom()',
            'private var random = SecureRandom()')

apple = Path('HAPCryptoTest.c').read_text()
with Path('homekit.properties').open('w') as output:
    for field in ('salt', 'user', 'pass', 'v', 'b', 'A', 'B', 'u', 'S', 'k', 'm1', 'm2'):
        value = re.search(rf'srp_{field}\[\] = (.*?);', apple, re.S)[1]
        encoded = (value.strip('"').encode().hex() if value.startswith('"') else
                   ''.join(re.findall(r'0x([0-9a-fA-F]{2})', value)))
        print(f'{field}={encoded}', file=output)
