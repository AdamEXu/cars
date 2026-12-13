package com.shilapi.xcertplay.airplay

import com.shilapi.xcertplay.iap2.wire.Iap2CsmFramer
import com.shilapi.xcertplay.iap2.wire.Iap2Frame
import com.shilapi.xcertplay.transport.*
import com.shilapi.xcertplay.transport.LockdownPlistValue.Dictionary
import com.shilapi.xcertplay.transport.LockdownPlistValue.Text

private fun frame(name: String, inputs: Map<String, Any>, message: Iap2Frame): Case {
    val encoded = message.encodedFrame()
    check(Iap2CsmFramer().offer(encoded).single() == message)
    return Case(name, inputs, mapOf("message_id" to message.messageId, "frame" to encoded))
}

private fun link(body: ByteArray): Case {
    val config = Iap2LinkConfig()
    val engine = Iap2LinkEngine(config)
    engine.start(wiredInitiator = false, nowMillis = 0)
    val marker = engine.takeOutput()
    engine.feed(marker, 1)
    val syn = engine.takeOutput()
    engine.feed(syn, 2)
    val ack = engine.takeOutput()
    engine.feed(ack, 3)
    check(engine.state() == Iap2LinkEngine.State.NORMAL && engine.takeOutput().isEmpty())
    engine.sendControl(body, 4)
    val packet = engine.takeOutput()
    engine.feed(packet, 5)
    val received = generateSequence(engine::pollEvent).filterIsInstance<Iap2LinkEngine.Event.Control>().single()
    check(received.bytes.contentEquals(body))
    return Case("link_loopback", mapOf("config" to config, "wired_initiator" to false, "control" to body,
        "times_millis" to (0..5).toList()),
        mapOf("marker" to marker, "syn" to syn, "ack" to ack, "control_packet" to packet))
}

private fun Vectors.iap2() {
    val base = Iap2IdentificationConfig("Cars", "Cars-1", "Test", "DEMO123", "1.2", "3", 4,
        locationInformationEnabled = true, vehicleStatusEnabled = true, vehicleSpeedEnabled = true)
    val radio = Iap2WirelessIdentification("02:00:00:00:00:02", "Test-SSID")
    val roles = linkedMapOf(
        "wired" to base,
        "bluetooth_bootstrap" to base.forWirelessLink(Iap2WirelessLinkRole.BLUETOOTH_BOOTSTRAP, radio),
        "runtime_tunnel" to base.forWirelessLink(Iap2WirelessLinkRole.RUNTIME_TUNNEL, radio),
    )
    val cases = roles.map { (role, config) ->
        frame("identification_$role", mapOf("config" to config), Iap2IdentificationClient.identificationInformation(config))
    }.toMutableList()
    val wired = Iap2WiredCarPlayEndpoint(listOf("fe80::1", "2001:db8::1"), 7000,
        bytes(32).toHexString(), "550.10", "02:00:00:00:00:01")
    val wireless = Iap2WirelessCarPlayEndpoint(radio.ssid, "test-only", 36, Iap2WirelessSecurity.WPA_WPA2,
        listOf("192.0.2.1", "fe80::1"), wired.airPlayPort, wired.deviceIdentifier!!, wired.publicKey,
        wired.sourceVersion, bytes(6, 2))
    cases += frame("wifi_5703", mapOf("endpoint" to wireless), Iap2WirelessControlClient.accessoryWiFiConfiguration(wireless))
    cases += frame("wired_4301", mapOf("endpoint" to wired), Iap2WiredControlClient.carPlayStartSession(wired))
    cases += frame("wireless_4301", mapOf("endpoint" to wireless), Iap2WirelessControlClient.carPlayStartSession(wireless))
    val power = Iap2WiredControlClient.powerSourceUpdate(2100)
    cases += frame("power_source_update", mapOf("available_current_ma" to 2100), power)
    Iap2WiredControlClient.subscriptions().forEachIndexed { index, message ->
        cases += frame("subscription_$index", mapOf("index" to index), message)
    }
    cases += link(power.encodedFrame())
    write("iap2", cases)
}

private fun xmlValue(value: LockdownPlistValue): Any = when (value) {
    is Dictionary -> value.entries.mapValues { xmlValue(it.value) }
    is Text -> value.value
    is LockdownPlistValue.Boolean -> value.value
    is LockdownPlistValue.Integer -> value.value
    is LockdownPlistValue.Data -> mapOf("data_hex" to value.bytes)
}

private fun xml(name: String, request: Dictionary): Case {
    lateinit var sent: ByteArray
    val capture = object : BlockingDuplexByteStream {
        override fun send(data: ByteArray) { sent = data }
        override fun recv(maxBytes: Int, timeoutMillis: Long): ByteArray = error("Unexpected read")
        override fun close() = Unit
    }
    LockdownPlistChannel(capture).use { it.send(request) }
    return Case(name, mapOf("request" to xmlValue(request)), mapOf("frame" to sent, "xml" to sent.copyOfRange(4, sent.size)))
}

fun Vectors.transport() {
    iap2()
    val record = LockdownPairRecord.restore(
        hostId = "12345678-0000-4000-8000-0123456789AB", systemBuid = "87654321-1111-4222-8333-BA9876543210",
        wifiMacAddress = "02:00:00:00:00:01", devicePublicKeyPem = bytes(1), hostPrivateKeyPem = bytes(1),
        rootPrivateKeyPem = bytes(1), deviceCertificatePem = bytes(8), hostCertificatePem = bytes(9, 20),
        rootCertificatePem = bytes(64, 192),
    )
    val label = Text("Cars <test> & 'demo' \"A\"")
    write("lockdown", listOf(
        xml("pair", Dictionary(linkedMapOf(
            "Label" to label, "PairRecord" to record.toPairRequestDictionary(), "Request" to Text("Pair"),
            "ProtocolVersion" to Text("2"),
            "PairingOptions" to Dictionary(mapOf("ExtendedPairingErrors" to LockdownPlistValue.Boolean(true))),
        ))),
        xml("start_session", Dictionary(linkedMapOf(
            "Label" to label, "Request" to Text("StartSession"), "HostID" to Text(record.hostId),
            "SystemBUID" to Text(record.systemBuid),
        ))),
        xml("start_service", Dictionary(linkedMapOf(
            "Request" to Text("StartService"), "Service" to Text("com.apple.carkit.service"),
        ))),
    ))
}
