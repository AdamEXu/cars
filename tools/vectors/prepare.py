from pathlib import Path
import re
import shutil


def replace(path, old, new):
    source = Path('core') / path
    text = source.read_text()
    assert text.count(old) == 1, path
    source.write_text(text.replace(old, new))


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
