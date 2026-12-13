package com.shilapi.xcertplay.airplay

import com.shilapi.xcertplay.airplay.AirPlayCrypto as Crypto
import com.shilapi.xcertplay.airplay.AirPlayCrypto.sha512
import com.shilapi.xcertplay.airplay.Srp6a.pad
import com.shilapi.xcertplay.airplay.Srp6a.toBigInt
import com.shilapi.xcertplay.airplay.Srp6a.toBytes
import java.io.File
import java.util.Properties

private const val USER = "Pair-Setup"
private const val CODE = "3939"
private val modulus = Srp6a.modulus()
private val generator = Srp6a.generator()
private val multiplier = toBigInt(sha512(toBytes(modulus), pad(generator)))

private data class Proof(val publicKey: ByteArray, val proof: ByteArray, val key: ByteArray) {
    fun checkServer(response: ByteArray) = check(sha512(publicKey, proof, key).contentEquals(response))
}

private fun controllerProof(salt: ByteArray, serverPublic: ByteArray, secret: ByteArray): Proof {
    val exponent = toBigInt(sha512(salt, sha512("$USER:$CODE".asciiBytes())))
    val privateKey = toBigInt(secret)
    val publicKey = pad(generator.modPow(privateKey, modulus))
    val scramble = toBigInt(sha512(publicKey, serverPublic))
    val base = toBigInt(serverPublic) - multiplier * generator.modPow(exponent, modulus)
    val shared = base.modPow(privateKey + scramble * exponent, modulus)
    val key = sha512(toBytes(shared))
    val hash = sha512(toBytes(modulus))
    sha512(toBytes(generator)).forEachIndexed { index, value ->
        hash[index] = (hash[index].toInt() xor value.toInt()).toByte()
    }
    return Proof(publicKey, sha512(hash, sha512(USER.asciiBytes()), salt, publicKey, serverPublic, key), key)
}

private fun homeKit(): Case {
    val values = Properties().apply { File("homekit.properties").inputStream().use { load(it) } }
    fun field(name: String) = values.getProperty(name).hexToByteArray()
    val username = field("user").decodeToString()
    val password = field("pass").decodeToString()
    val random = pin(FixedRandom(field("salt") + field("b")))
    val session = Srp6a.start(username, password)
    check(session.publicKey.contentEquals(field("B")))
    val result = session.verify(field("A"), field("m1"))
    check(result.ok && field("k").contentEquals(result.sessionKey) && field("m2").contentEquals(result.serverProof))
    return Case("homekit_3072_sha512", mapOf(
        "username" to username, "password" to password, "salt" to field("salt"), "b" to field("b"),
        "A" to field("A"), "M1" to field("m1"),
    ), mapOf("B" to session.publicKey, "K" to result.sessionKey!!, "M2" to result.serverProof!!,
        "v" to field("v"), "u" to field("u"), "S" to field("S")), random.consumed,
        "https://github.com/apple/HomeKitADK/blob/fb201f98f5fdc7fef6a455054f08b59cca5d1ec8/Tests/HAPCryptoTest.c (srp_*)")
}

private fun tlv(vararg items: Pair<Int, ByteArray>) = Tlv8Codec.encode(items.map { Tlv8Item(it.first, it.second) })
private fun derive(key: ByteArray, purpose: String) =
    Crypto.hkdfSha512(key, "$purpose-Salt".asciiBytes(), "$purpose-Info".asciiBytes())

fun Vectors.pairing() {
    val identities = pin("pairing identities")
    val accessory = Crypto.ed25519Generate()
    val controller = Crypto.ed25519Generate()
    val identity = AirPlayIdentity(accessory.privateKey, accessory.publicKey, "10101010-2020-4030-8040-505050505050")
    val accessoryId = identity.pairingId.asciiBytes()
    val controllerId = "11111111-2222-4333-8444-555555555555".asciiBytes()
    val inputs = mapOf(
        "identity_random" to identities.consumed, "accessory_id" to identity.pairingId,
        "accessory_private_key" to identity.privateKey, "accessory_public_key" to identity.publicKey,
        "controller_id" to controllerId.decodeToString(), "controller_private_key" to controller.privateKey,
        "controller_public_key" to controller.publicKey,
    )
    val store = PairingStore()
    val setup = PairSetup(identity, store)
    val random = pin("pair setup")
    val request1 = tlv(6 to byteArrayOf(1), 0 to byteArrayOf(0))
    val response2 = setup.handle(request1)
    val fields = Tlv8Codec.decode(response2)
    val salt = fields.getValue(2)
    val serverPublic = fields.getValue(3)
    val secret = bytes(32, 79)
    val client = controllerProof(salt, serverPublic, secret)
    val request3 = tlv(6 to byteArrayOf(3), 3 to client.publicKey, 4 to client.proof)
    val response4 = setup.handle(request3)
    client.checkServer(Tlv8Codec.decode(response4).getValue(4))
    val encryptionKey = derive(client.key, "Pair-Setup-Encrypt")
    val signed = derive(client.key, "Pair-Setup-Controller-Sign") + controllerId + controller.publicKey
    val inner = tlv(1 to controllerId, 3 to controller.publicKey, 10 to Crypto.ed25519Sign(controller.privateKey, signed))
    val request5 = tlv(6 to byteArrayOf(5), 5 to Crypto.chachaSeal(encryptionKey, Crypto.nonceLabel("PS-Msg05"), inner))
    val response6 = setup.handle(request5)
    val reply = Tlv8Codec.decode(Crypto.chachaOpen(encryptionKey, Crypto.nonceLabel("PS-Msg06"),
        Tlv8Codec.decode(response6).getValue(5)))
    check(reply.getValue(1).contentEquals(accessoryId) && reply.getValue(3).contentEquals(identity.publicKey))
    check(Crypto.ed25519Verify(identity.publicKey, derive(client.key, "Pair-Setup-Accessory-Sign") +
        accessoryId + identity.publicKey, reply.getValue(10)))
    val stored = checkNotNull(store.get(controllerId.decodeToString()))
    check(setup.complete && stored.contentEquals(controller.publicKey))
    write("pair_setup", listOf(Case("paired", inputs + mapOf(
        "a" to secret, "m1" to request1, "m3" to request3, "m5" to request5,
    ), mapOf("m2" to response2, "m4" to response4, "m6" to response6, "stored_key" to stored,
        "session_key" to client.key, "complete" to setup.complete), random.consumed)))

    val privateKey = random.consumed.copyOfRange(16, 48)
    val verifier = generator.modPow(toBigInt(sha512(salt, sha512("$USER:$CODE".asciiBytes()))), modulus)
    val session = Srp6aSession(salt, toBigInt(serverPublic), USER.asciiBytes(), verifier, toBigInt(privateKey))
    val result = session.verify(client.publicKey, client.proof)
    check(result.ok && client.key.contentEquals(result.sessionKey))
    client.checkServer(checkNotNull(result.serverProof))
    write("srp", listOf(Case("carplay", mapOf(
        "username" to USER, "password" to CODE, "salt" to salt, "b" to privateKey, "a" to secret,
        "A" to client.publicKey, "M1" to client.proof,
    ), mapOf("B" to session.publicKey, "K" to result.sessionKey!!, "M2" to result.serverProof), random.consumed), homeKit()))

    val verify = PairVerify(identity, store)
    val phoneRandom = pin("verify controller")
    val ephemeral = Crypto.x25519Generate()
    val serverRandom = pin("verify responder")
    val verify1 = tlv(6 to byteArrayOf(1), 3 to ephemeral.publicKey)
    val verify2 = verify.handle(verify1)
    val challenge = Tlv8Codec.decode(verify2)
    val peer = challenge.getValue(3)
    val shared = Crypto.x25519Shared(ephemeral.privateKey, peer)
    check(shared.contentEquals(verify.shared))
    val verifyKey = derive(shared, "Pair-Verify-Encrypt")
    val opened = Tlv8Codec.decode(Crypto.chachaOpen(verifyKey, Crypto.nonceLabel("PV-Msg02"), challenge.getValue(5)))
    check(opened.getValue(1).contentEquals(accessoryId))
    check(Crypto.ed25519Verify(identity.publicKey, peer + accessoryId + ephemeral.publicKey, opened.getValue(10)))
    val signature = Crypto.ed25519Sign(controller.privateKey, ephemeral.publicKey + controllerId + peer)
    val sealed = Crypto.chachaSeal(verifyKey, Crypto.nonceLabel("PV-Msg03"), tlv(1 to controllerId, 10 to signature))
    val verify3 = tlv(6 to byteArrayOf(3), 5 to sealed)
    val verify4 = verify.handle(verify3)
    check(verify.isVerified && verify.verifiedControllerId == controllerId.decodeToString())
    val keys = checkNotNull(verify.controlKeys)
    write("pair_verify", listOf(Case("verified", inputs + mapOf(
        "controller_random" to phoneRandom.consumed, "m1" to verify1, "m3" to verify3,
    ), mapOf("m2" to verify2, "m4" to verify4, "shared" to shared, "read_key" to keys.readKey,
        "write_key" to keys.writeKey, "controller_id" to verify.verifiedControllerId!!), serverRandom.consumed)))
}
