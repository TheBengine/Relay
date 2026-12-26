plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// What scripts/build.sh made: lib/<abi>/*.so, webrtc.jar and web/ (the interface).
val made = file(providers.gradleProperty("relay.made").getOrElse("build/made"))
val relayVersion = providers.gradleProperty("relay.version").getOrElse("0.0.0")
val relayBuild = providers.gradleProperty("relay.build").getOrElse("1").toInt()

android {
    namespace = "io.github.thebengine.relay"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "io.github.thebengine.relay"
        // WebView on older phones is no longer kept new enough for the interface.
        minSdk = 26
        targetSdk = 36
        versionCode = relayBuild
        versionName = relayVersion
    }

    signingConfigs {
        // Test copies only, so one can be installed over the last. Everybody can
        // read this key; a released Relay is signed with another one.
        create("tryout") {
            storeFile = file("tryout.p12")
            storeType = "PKCS12"
            storePassword = "relay-tryout"
            keyAlias = "tryout"
            keyPassword = "relay-tryout"
        }
    }

    buildTypes {
        release { isMinifyEnabled = false }
        // To try on a phone: its own name, beside a released Relay.
        create("tryout") {
            initWith(getByName("release"))
            applicationIdSuffix = ".tryout"
            signingConfig = signingConfigs.getByName("tryout")
        }
        // For the emulator: a test may look into the page.
        debug {
            applicationIdSuffix = ".debug"
            signingConfig = signingConfigs.getByName("tryout")
        }
        // A second one beside it, for somebody to be in a call with.
        create("friend") {
            initWith(getByName("debug"))
            applicationIdSuffix = ".friend"
        }
        // The same as debug with a higher number, to update to.
        create("newer") { initWith(getByName("debug")) }
    }

    sourceSets["main"].jniLibs.srcDir(made.resolve("lib"))
    sourceSets["main"].assets.srcDir(made.resolve("assets"))

    packaging {
        // Relay starts its connection helper as a program, so it must be a file.
        jniLibs.useLegacyPackaging = true
        resources.excludes += "**/*.kotlin_metadata"
    }
    // Every name of the interface is wanted, also those aapt leaves out.
    androidResources { ignoreAssetsPattern = "" }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { buildConfig = true }
}

androidComponents.onVariants(androidComponents.selector().withBuildType("newer")) { variant ->
    variant.outputs.forEach { it.versionCode.set(relayBuild + 1) }
}

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("androidx.core:core-ktx:1.16.0")
    // The browser over Relay's window while somebody signs in.
    implementation("androidx.browser:browser:1.8.0")
    implementation(files(made.resolve("webrtc.jar")))
}
