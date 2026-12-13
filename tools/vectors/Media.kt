package com.shilapi.xcertplay.airplay

import com.shilapi.xcertplay.airplay.AirPlayCrypto as Crypto
import java.math.BigInteger
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit

private fun plistValue(value: Any?): Any = when (value) {
    is ByteArray -> mapOf("data_hex" to value)
    is BigInteger -> mapOf("uint" to value.toString())
    is Map<*, *> -> value.mapValues { plistValue(it.value) }
    is List<*> -> value.map(::plistValue)
    else -> checkNotNull(value)
}

private fun plist(name: String, value: Any, inputs: Map<String, Any> = emptyMap()): Case {
    val encoded = BplistCodec.encode(value)
    val decoded = BplistCodec.decode(encoded)
    if (value !is BigInteger) check(BplistCodec.encode(decoded).contentEquals(encoded))
    return Case(name, inputs + ("value" to plistValue(value)), mapOf("encoded" to encoded, "decoded" to plistValue(decoded)))
}

private fun Vectors.bplist() {
    val config = AirPlayConfig("Cars", "02:00:00:00:00:01", "02:00:00:00:00:02", "550.10", AirPlayDisplayConfig(800, 480))
    val cases = listOf(0L, 255L, 256L, 65535L, 65536L, 0xffffffffL, 0x100000000L, Long.MAX_VALUE, -1L)
        .map { plist("integer_$it", it) }
    write("bplist", cases + listOf(
        plist("unsigned_max", BigInteger("18446744073709551615")),
        plist("real", -0.25),
        plist("unicode", "音楽 🎵"),
        plist("data_15", bytes(15)),
        plist("nested", linkedMapOf("empty" to listOf<Int>(), "items" to listOf(true, false, mapOf("blob" to bytes(16))))),
        plist("default_info", AirPlayInfoPlist.build(config), mapOf("config" to config)),
        plist("setup_session", linkedMapOf("timingPort" to 50001, "eventPort" to 50002,
            "enabledFeatures" to setupEnabledFeatures(config, null))),
        plist("setup_streams", mapOf("streams" to listOf(
            linkedMapOf("type" to 110, "dataPort" to 50003),
            linkedMapOf("type" to 100, "dataPort" to 50004, "controlPort" to 50005),
        ))),
    ))
}

private fun screen(counter: Long): Case {
    val key = bytes(32, 32)
    val payload = "00000003650102000000024103".hexToByteArray()
    val header = ByteBuffer.allocate(128).order(ByteOrder.LITTLE_ENDIAN)
        .putInt(payload.size + 16).putInt(0).putLong(0x1234567880000000L + counter).array()
    val sealed = Crypto.chachaSeal(key, Crypto.nonce64(counter), payload, header)
    val opened = ScreenCodec.decryptFrame(key, counter, header, sealed)
    check(opened.contentEquals(payload))
    return Case("frame_$counter", mapOf("key" to key, "counter" to counter, "header" to header, "plaintext" to payload),
        mapOf("sealed" to sealed, "annex_b" to ScreenCodec.lengthPrefixedToAnnexB(opened),
            "sender_nanos" to ScreenCodec.senderNanos(header)))
}

private fun audio(counter: Long): Case {
    val key = bytes(32, 64)
    val header = "8060fffff102030455667788".hexToByteArray()
    val payload = bytes(33, 231)
    val nonce = Crypto.nonce64(counter)
    val sealed = Crypto.chachaSeal(key, nonce, payload, header.copyOfRange(4, 12))
    val packet = header + sealed + nonce.copyOfRange(4, 12)
    val received = CompletableFuture<Pair<ByteArray, Int>>()
    AudioStream(key, 100).use { stream ->
        val port = stream.listen(object : AudioStream.Listener {
            override fun onPacket(wire: ByteArray, rtp: ByteArray?, sample: Int?, error: Throwable?) {
                if (!wire.contentEquals(packet)) return
                if (error != null) received.completeExceptionally(error)
                else received.complete(checkNotNull(rtp) to checkNotNull(sample))
            }
        }).first
        val loopback = InetAddress.getByName("::1")
        DatagramSocket(0, loopback).use { it.send(DatagramPacket(packet, packet.size, loopback, port)) }
        val (rtp, sample) = received.get(5, TimeUnit.SECONDS)
        check(rtp.contentEquals(header + payload))
        return Case("rtp_$counter", mapOf("key" to key, "counter" to counter, "header" to header, "payload" to payload),
            mapOf("packet" to packet, "rtp" to rtp, "sample" to sample))
    }
}

private fun microphone(start: MicrophoneCounters): Case {
    val key = bytes(32, 96)
    val pcm = bytes(32, 241)
    val body = MicrophonePacketizer.toWirePcm(pcm)
    val counters = MicrophoneCounters(start.sequence, start.timestamp, start.nonce)
    val packet = MicrophonePacketizer.sealPacket(key, 96, counters, body, 16)
    return Case("pcm_${start.nonce}", mapOf("key" to key, "payload_type" to 96, "counters" to start,
        "pcm_le" to pcm, "samples" to 16), mapOf("wire_pcm" to body, "packet" to packet, "counters" to counters))
}

fun Vectors.media() {
    bplist()
    write("screen", listOf(screen(0), screen(1)))
    write("audio", listOf(audio(0), audio(0x0102030405)))
    write("microphone", listOf(microphone(MicrophoneCounters()), microphone(MicrophoneCounters(65535, -8, 255))))
}
