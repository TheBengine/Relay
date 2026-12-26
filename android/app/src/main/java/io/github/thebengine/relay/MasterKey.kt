package io.github.thebengine.relay

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.io.FileOutputStream
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The key Relay's saved sign-ins and encryption keys are locked with. It lies in
 * the app's folder, locked itself by a key that the phone's key store never
 * hands out.
 */
object MasterKey {
    private const val STORE = "AndroidKeyStore"
    private const val NAME = "relay-master"
    private const val NONCE = 12
    private const val LENGTH = 32

    fun open(file: File): ByteArray {
        if (file.exists()) {
            // A key that no longer opens is never replaced: that would throw away
            // every saved sign-in without a word.
            val saved = file.readBytes()
            val key = cipher(Cipher.DECRYPT_MODE, saved.copyOf(NONCE)).doFinal(saved, NONCE, saved.size - NONCE)
            check(key.size == LENGTH)
            return key
        }
        val key = ByteArray(LENGTH).also(SecureRandom()::nextBytes)
        val cipher = cipher(Cipher.ENCRYPT_MODE, null)
        val temporary = File(file.path + ".new")
        FileOutputStream(temporary).use {
            it.write(cipher.iv + cipher.doFinal(key))
            it.fd.sync()
        }
        check(temporary.renameTo(file))
        return key
    }

    private fun cipher(mode: Int, nonce: ByteArray?): Cipher =
        Cipher.getInstance("AES/GCM/NoPadding").apply {
            if (nonce == null) init(mode, wrapping()) else init(mode, wrapping(), GCMParameterSpec(128, nonce))
        }

    private fun wrapping(): SecretKey {
        val store = KeyStore.getInstance(STORE).apply { load(null) }
        (store.getKey(NAME, null) as? SecretKey)?.let { return it }
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE).run {
            init(
                KeyGenParameterSpec.Builder(NAME, purposes)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .build(),
            )
            generateKey()
        }
    }
}
