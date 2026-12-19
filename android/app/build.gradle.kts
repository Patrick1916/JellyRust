import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

// Version kommt aus der Cargo.toml im Hauptverzeichnis, damit PC, TV und
// Android immer dieselbe Nummer tragen.
val appVersion: String = run {
    val cargo = rootProject.file("../Cargo.toml").readLines()
    cargo.first { it.startsWith("version = ") }.substringAfter('"').substringBefore('"')
}
val versionParts = appVersion.split('.').map { it.toInt() }
val appVersionCode = versionParts[0] * 1_000_000 + versionParts[1] * 1_000 + versionParts[2]

// Signatur für Releases: aus Umgebungsvariablen (CI) oder keystore.properties
// (lokal). Fehlt beides, wird mit dem Debug-Schlüssel signiert.
val keystoreProps = Properties().apply {
    val f = rootProject.file("keystore.properties")
    if (f.exists()) f.inputStream().use { load(it) }
}
fun signingValue(env: String, prop: String): String? =
    System.getenv(env)?.takeIf { it.isNotBlank() } ?: keystoreProps.getProperty(prop)

android {
    namespace = "io.github.patrick1916.jellyrust"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        applicationId = "io.github.patrick1916.jellyrust"
        minSdk = 26
        targetSdk = 37
        versionCode = appVersionCode
        versionName = appVersion
        // 32-Bit-x86 gibt es praktisch nicht mehr; hält die universelle APK kleiner.
        ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
    }

    signingConfigs {
        val storeFile = signingValue("JELLYRUST_KEYSTORE", "storeFile")
        if (storeFile != null) {
            create("release") {
                this.storeFile = file(storeFile)
                storePassword = signingValue("JELLYRUST_KEYSTORE_PASSWORD", "storePassword")
                keyAlias = signingValue("JELLYRUST_KEY_ALIAS", "keyAlias") ?: "jellyrust"
                keyPassword = signingValue("JELLYRUST_KEY_PASSWORD", "keyPassword")
                    ?: signingValue("JELLYRUST_KEYSTORE_PASSWORD", "storePassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
        debug {
            applicationIdSuffix = ".debug"
        }
    }

    // Eine APK je Prozessor-Architektur (kleiner) plus eine universelle.
    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "armeabi-v7a", "x86_64")
            isUniversalApk = true
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        jniLibs {
            // libmpv bringt seine .so-Dateien unkomprimiert am besten mit.
            useLegacyPackaging = false
        }
    }

    testOptions {
        unitTests.isReturnDefaultValues = true
        unitTests.isIncludeAndroidResources = true
        unitTests.all {
            // Für Tests gegen einen echten Jellyfin-Server (siehe ApiIntegrationTest).
            listOf("JELLYFIN_TEST_URL", "JELLYFIN_TEST_USER", "JELLYFIN_TEST_PASSWORD", "JELLYRUST_SCREENSHOTS").forEach { k ->
                System.getenv(k)?.let { v -> it.systemProperty(k, v) }
            }
            // Im CI-Protokoll sehen, welcher Test lief, falls die JVM abbricht.
            it.testLogging {
                events("started", "passed", "skipped", "failed")
                exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
            }
            if (System.getenv("JELLYRUST_SCREENSHOTS") != null) {
                it.systemProperty("roborazzi.test.record", "true")
                // Jede Testklasse in eigener JVM: die App hält Zustand in Objekten.
                it.forkEvery = 1
            }
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.navigation.compose)
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.coil.compose)
    implementation(libs.coil.okhttp)
    implementation(libs.okhttp)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.libmpv)

    testImplementation(libs.junit)
    testImplementation(libs.okhttp.tls)
    testImplementation(libs.okhttp.mockwebserver)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.robolectric)
    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test.junit4)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)
    debugImplementation(libs.compose.ui.test.manifest)
}
