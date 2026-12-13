package com.shilapi.xcertplay.airplay

fun Vectors.framing() {
    val items = linkedMapOf(
        "empty" to listOf(Tlv8Item(0, byteArrayOf())),
        "boundary" to listOf(Tlv8Item(2, bytes(255)), Tlv8Item(4, bytes(256))),
        "fragments" to listOf(Tlv8Item(3, bytes(511))),
        "separator" to listOf(Tlv8Item(1, bytes(255)), Tlv8Item(1, bytes(2, 240))),
    )
    write("tlv8", items.map { (name, values) ->
        val wire = Tlv8Codec.encode(values)
        Case(name, mapOf("items" to values), mapOf("encoded" to wire, "decoded" to Tlv8Codec.decode(wire).toSortedMap()))
    })

    val first = "POST /pair-setup HTTP/1.1\r\nCSeq: 1\r\nCoNtEnT-LeNgTh: 3\r\n\r\n".asciiBytes() + byteArrayOf(6, 1, 1)
    val second = "OPTIONS * RTSP/1.0\r\nCSeq: 42\r\nX-Name: a:b \r\n\r\n".asciiBytes()
    val response = RtspMessage.Response(headers = mapOf("Content-Type" to "application/octet-stream"), body = bytes(8, 252))
    val missing = RtspMessage.Response(status = 404)
    write("rtsp", listOf(
        "split_header" to first.copyOf(15), "split_body" to first.copyOf(first.size - 1),
        "pipelined" to (first + second + first.copyOf(17)),
    ).map { (name, wire) ->
        val parsed = RtspMessage.parseMessages(wire)
        val responses = listOf(response, missing).take(parsed.messages.size)
        Case(name, mapOf("buffer" to wire, "responses" to responses), mapOf(
            "messages" to parsed.messages.map { it.copy(headers = it.headers.toSortedMap()) }, "rest" to parsed.rest,
            "encoded" to parsed.messages.zip(responses, RtspMessage::buildResponse),
        ))
    })

    val key = bytes(32, 112)
    val reverse = bytes(32, 37)
    val writer = ControlCipher(reverse, key)
    val reader = ControlCipher(key, reverse)
    val plaintexts = listOf(first, byteArrayOf(), second)
    val frames = plaintexts.map(writer::encrypt)
    val wire = concatBytes(*frames.toTypedArray())
    val splits = listOf(1, frames[0].size + 5, wire.size - 1, wire.size)
    var offset = 0
    var rest = byteArrayOf()
    val reads = splits.map { end ->
        val result = reader.decrypt(rest + wire.copyOfRange(offset, end))
        offset = end
        rest = result.rest
        result
    }
    check(rest.isEmpty() && reads.flatMap { it.data.toList() } == plaintexts.flatMap { it.toList() })
    val large = bytes(0x4001)
    val chunked = reader.encrypt(large)
    check(writer.decrypt(chunked).data.contentEquals(large))
    write("control_cipher", listOf(Case("duplex", mapOf(
        "read_key" to reverse, "write_key" to key, "plaintexts" to plaintexts, "split_ends" to splits,
        "reverse_plaintext" to large,
    ), mapOf("frames" to frames, "reads" to reads, "reverse_frames" to chunked))))
}
