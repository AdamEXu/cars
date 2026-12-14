package com.shilapi.xcertplay.airplay

import com.google.gson.GsonBuilder
import com.google.gson.JsonPrimitive
import com.google.gson.JsonSerializer
import java.io.File
import java.security.SecureRandom
import com.shilapi.xcertplay.airplay.AirPlayCrypto as Crypto

private val json = GsonBuilder()
    .registerTypeAdapter(ByteArray::class.java, JsonSerializer<ByteArray> { bytes, _, _ ->
        JsonPrimitive(bytes.toHexString())
    })
    .setPrettyPrinting().disableHtmlEscaping().create()

fun bytes(size: Int, first: Int = 0) = ByteArray(size) { (first + it).toByte() }

class FixedRandom(private val stream: ByteArray) : SecureRandom() {
    constructor(label: String) : this(Crypto.sha512(label.toByteArray()))
    private var offset = 0
    val consumed get() = stream.copyOf(offset)

    override fun nextBytes(bytes: ByteArray) {
        stream.copyInto(bytes, 0, offset, offset + bytes.size)
        offset += bytes.size
    }
}

fun pin(label: String) = pin(FixedRandom(label))

fun pin(random: FixedRandom): FixedRandom {
    for (target in listOf(Crypto, Srp6a)) {
        target.javaClass.getDeclaredField("random").apply {
            isAccessible = true
            set(target, random)
        }
    }
    return random
}

data class Case(
    val name: String,
    val inputs: Map<String, Any>,
    val outputs: Map<String, Any>,
    val random: ByteArray = byteArrayOf(),
    val reference: String? = null,
)

class Vectors(private val directory: File) {
    fun write(name: String, cases: List<Case>) {
        val data = mapOf(
            "source" to "DiPlay 28d6002ba00320f0ba745212160b08759e4f60b9 / ChairPlay f70368f9f1ea7046c436b772ba361d93dc86f9b7",
            "cases" to cases,
        )
        File(directory, "$name.json").writeText(json.toJson(data) + "\n")
    }
}

fun main(args: Array<String>) {
    val vectors = Vectors(File(args.single()))
    vectors.crypto()
    vectors.framing()
    vectors.info()
    vectors.pairing()
    vectors.media()
    vectors.transport()
}
