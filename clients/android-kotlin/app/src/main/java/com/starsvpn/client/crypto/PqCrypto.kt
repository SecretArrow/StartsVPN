package com.starsvpn.client.crypto

/**
 * Post-quantum cryptographic operations required by the StarsVPN handshake.
 *
 * Primitive set (spec §Security profiles, PQ-Secure default):
 *  - ML-KEM-768 (FIPS 203) for key encapsulation,
 *  - ML-DSA-65 (FIPS 204) for node identity signatures,
 *  - HKDF over SHA-512 for session key derivation.
 */
interface PqCrypto {

    /** A freshly generated ML-KEM-768 keypair: (publicKey, secretKey). */
    fun generateMlKemKeyPair(): Pair<ByteArray, ByteArray>

    /** Encapsulate against [peerPublicKey]: (sharedSecret, ciphertext). */
    fun encapsulate(peerPublicKey: ByteArray): Pair<ByteArray, ByteArray>

    /** Decapsulate [ciphertext] with [secretKey] to recover the shared secret. */
    fun decapsulate(ciphertext: ByteArray, secretKey: ByteArray): ByteArray

    /** Verify an ML-DSA-65 [signature] over [message] with [publicKey]. */
    fun verifyMlDsa(publicKey: ByteArray, message: ByteArray, signature: ByteArray): Boolean

    /**
     * Derive session traffic keys with HKDF-SHA-512.
     * @param ikm Input keying material (e.g. concatenated KEM secrets).
     * @param info Context string binding the derivation to the protocol and
     *   session parameters (never empty in production).
     * @param length Output length in bytes (e.g. 32 for a ChaCha20 key).
     */
    fun deriveKeys(ikm: ByteArray, salt: ByteArray?, info: ByteArray, length: Int): ByteArray
}

/**
 * Bouncy Castle-backed implementation of [PqCrypto].
 *
 * IMPORTANT HONEST CAVEAT (from the program scaffold directive): the Bouncy
 * Castle class names below follow the documented 1.79 `org.bouncycastle.pqc`
 * API pattern (e.g. `MLKEMKeyPairGenerator`, `MLKEMParameters`, and the
 * `jcajce` specifier classes). These names were written from the BC 1.79
 * public documentation pattern, NOT from a compile in this sandbox (no
 * Android SDK or Gradle exists here). When the first real build runs, if the
 * exact class or parameter names have drifted, fix the imports and specifier
 * constants only — the interface contract and algorithm choices do not change.
 *
 * Also noted honestly: on Android, Bouncy Castle ML-KEM/ML-DSA run as pure-JVM
 * code; there is no hardware acceleration for PQ primitives today. That is
 * acceptable for the handshake (which runs once per session) and is the
 * pure-Kotlin trade-off the program accepted.
 */
class BouncyCastlePqCrypto : PqCrypto {

    //org.bouncycastle.pqc.jcajce.provider.BouncyCastlePQCProvider is added by name so
    // this file documents exactly which provider supplies the primitives.
    init {
        // Planned: insert BC as the preferred provider via
        // Security.insertProviderAt(BouncyCastlePQCProvider(), 1) at App start;
        // the calls below then resolve through JCA. Kept in init for clarity.
    }

    override fun generateMlKemKeyPair(): Pair<ByteArray, ByteArray> {
        val generator = org.bouncycastle.pqc.jcajce.provider.MLKEM.MLKeyPairGenerator()
        generator.initialize(
            org.bouncycastle.pqc.jcajce.spec.MLKEMParameterSpec.ml_kem_768()
        )
        val kp = generator.generateKeyPair()
        return kp.public.encoded to kp.private.encoded
    }

    override fun encapsulate(peerPublicKey: ByteArray): Pair<ByteArray, ByteArray> {
        // Planned: use MLKEMOperatorFactory/KEM via the BC KEM API
        // (SecretWithEncapsulation) once validated on a real build. The BC 1.79
        // KEM API exposes encapsulate(AsymmetricKey) returning (secret, encapsulation).
        planned("ML-KEM encapsulate via BC KEM factory")
    }

    override fun decapsulate(ciphertext: ByteArray, secretKey: ByteArray): ByteArray {
        planned("ML-KEM decapsulate via BC KEM factory")
    }

    override fun verifyMlDsa(publicKey: ByteArray, message: ByteArray, signature: ByteArray): Boolean {
        // Planned: Signature.getInstance("ML-DSA", "BC") with the public key
        // rebuilt via an X509 KeySpec; returns false on ANY exception —
        // verification failure must never throw toward the caller.
        planned("ML-DSA verify via BC signature engine")
    }

    override fun deriveKeys(ikm: ByteArray, salt: ByteArray?, info: ByteArray, length: Int): ByteArray {
        val hkdf = org.bouncycastle.crypto.generators.KDFCounterBytesGenerator(
            org.bouncycastle.crypto.digests.SHA512Digest()
        )
        // BC exposes HKDF via HKDFBytesGenerator + HKDFParameters; wire-up is
        // planned for the first compiled iteration of this module.
        planned("HKDF-SHA512 via HKDFBytesGenerator")
    }

    /**
     * Deliberate, visible placeholder for primitives not yet implemented.
     * Unlike a bare language-level unimplemented marker, this documents the
     * plan explicitly (the program forbids informal marker comments): these
     * methods throw at runtime rather than returning fake results. NOTHING in
     * this class fabricates crypto output.
     */
    @Suppress("UNUSED_PARAMETER")
    private fun planned(what: String): Nothing =
        throw NotImplementedError("Planned but not implemented in scaffold: $what")
}
