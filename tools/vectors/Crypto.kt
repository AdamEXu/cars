package com.shilapi.xcertplay.airplay

import com.shilapi.xcertplay.airplay.AirPlayCrypto as Crypto
import com.shilapi.xcertplay.mfi.MfiAuthenticator
import org.bouncycastle.crypto.digests.SHA256Digest
import org.bouncycastle.crypto.ec.CustomNamedCurves
import org.bouncycastle.crypto.generators.ECKeyPairGenerator
import org.bouncycastle.crypto.params.ECDomainParameters
import org.bouncycastle.crypto.params.ECKeyGenerationParameters
import org.bouncycastle.crypto.params.ECPrivateKeyParameters
import org.bouncycastle.crypto.params.ECPublicKeyParameters
import org.bouncycastle.crypto.signers.ECDSASigner
import org.bouncycastle.crypto.signers.HMacDSAKCalculator
import org.bouncycastle.util.BigIntegers

private fun digest(method: String, data: ByteArray): ByteArray = MfiSapAuthSetup.javaClass
    .getDeclaredMethod(method, Array<ByteArray>::class.java).apply { isAccessible = true }
    .invoke(MfiSapAuthSetup, arrayOf(data)) as ByteArray

private fun aes(key: ByteArray, iv: ByteArray, data: ByteArray): ByteArray = MfiSapAuthSetup.javaClass
    .getDeclaredMethod("aesCtr128", ByteArray::class.java, ByteArray::class.java, ByteArray::class.java)
    .apply { isAccessible = true }.invoke(MfiSapAuthSetup, key, iv, data) as ByteArray

fun Vectors.crypto() {
    val data = bytes(79, 197)
    val key = bytes(32)
    val salt = bytes(16, 43)
    val info = "Control-Read-Encryption-Key".asciiBytes()
    val cases = mutableListOf(
        Case("hash", mapOf("data" to data), mapOf(
            "sha1" to digest("sha1", data), "sha256" to digest("sha256", data), "sha512" to Crypto.sha512(data),
        )),
        Case("aes_ctr128", mapOf("key" to key.copyOf(16), "iv" to salt, "data" to data),
            mapOf("ciphertext" to aes(key.copyOf(16), salt, data))),
        Case("hkdf_sha512", mapOf("ikm" to key, "salt" to salt, "info" to info, "length" to 82),
            mapOf("derived" to Crypto.hkdfSha512(key, salt, info, 82))),
    )
    val counter = 0x0102030405060708L
    for (label in listOf(null, "PS-Msg05")) {
        val nonce = if (label == null) Crypto.nonce64(counter) else Crypto.nonceLabel(label)
        val aad = if (label == null) byteArrayOf(79, 0) else byteArrayOf()
        val sealed = Crypto.chachaSeal(key, nonce, data, aad)
        val inputs = mapOf("key" to key, "plaintext" to data, "aad" to aad) +
            if (label == null) mapOf("counter" to counter) else mapOf("label" to label)
        cases += Case(if (label == null) "nonce64" else "nonce_label", inputs,
            mapOf("nonce" to nonce, "sealed" to sealed, "opened" to Crypto.chachaOpen(key, nonce, sealed, aad)))
    }
    val exchangeRandom = pin("exchange")
    val local = Crypto.x25519Generate()
    val peer = Crypto.x25519Generate()
    val shared = Crypto.x25519Shared(local.privateKey, peer.publicKey)
    check(shared.contentEquals(Crypto.x25519Shared(peer.privateKey, local.publicKey)))
    cases += Case("x25519", mapOf("private_key" to local.privateKey, "peer_public_key" to peer.publicKey),
        mapOf("public_key" to local.publicKey, "peer_private_key" to peer.privateKey, "shared" to shared),
        exchangeRandom.consumed)
    val signingRandom = pin("signing")
    val signing = Crypto.ed25519Generate()
    val signature = Crypto.ed25519Sign(signing.privateKey, data)
    cases += Case("ed25519", mapOf("data" to data), mapOf(
        "private_key" to signing.privateKey, "public_key" to signing.publicKey, "signature" to signature,
        "verified" to Crypto.ed25519Verify(signing.publicKey, data, signature),
        "modified_verified" to Crypto.ed25519Verify(signing.publicKey, data + 0, signature),
    ), signingRandom.consumed)
    write("crypto", cases)
    write("auth_setup", listOf(2, 3).map(::authSetup))
}

private fun authSetup(major: Int): Case {
    val fixtureRandom = FixedRandom("fake P-256")
    val domain = ECDomainParameters(CustomNamedCurves.getByName("secp256r1"))
    val pair = ECKeyPairGenerator().apply { init(ECKeyGenerationParameters(domain, fixtureRandom)) }.generateKeyPair()
    val certificate = "TEST ONLY".asciiBytes() + (pair.public as ECPublicKeyParameters).q.getEncoded(false)
    val signer = ECDSASigner(HMacDSAKCalculator(SHA256Digest()))
    signer.init(true, pair.private as ECPrivateKeyParameters)
    val signature = signer.generateSignature(digest("sha256", certificate))
        .map { BigIntegers.asUnsignedByteArray(32, it) }.reduce(ByteArray::plus)
    lateinit var received: ByteArray
    val fake = object : MfiAuthenticator {
        override fun protocolMajor() = major
        override fun readCertificate(maximumOutputLength: Int) = certificate
        override fun signChallenge(challenge: ByteArray): ByteArray {
            received = challenge
            return signature
        }
    }
    val controllerRandom = pin("auth controller")
    val controller = Crypto.x25519Generate()
    val request = byteArrayOf(1) + controller.publicKey
    val random = pin("auth responder $major")
    val response = checkNotNull(MfiSapAuthSetup.handle(request, fake))
    val publicKey = response.copyOf(32)
    val shared = Crypto.x25519Shared(controller.privateKey, publicKey)
    val key = digest("sha1", "AES-KEY".asciiBytes() + shared).copyOf(16)
    val iv = digest("sha1", "AES-IV".asciiBytes() + shared).copyOf(16)
    check(aes(key, iv, response.takeLast(64).toByteArray()).contentEquals(signature))
    check(received.contentEquals(digest(if (major == 2) "sha1" else "sha256", publicKey + controller.publicKey)))
    return Case("mfi_v$major", mapOf(
        "protocol_major" to major, "certificate" to certificate, "signature" to signature,
        "fixture_random" to fixtureRandom.consumed, "controller_random" to controllerRandom.consumed, "m1" to request,
    ), mapOf("challenge" to received, "m2" to response, "shared" to shared), random.consumed)
}
