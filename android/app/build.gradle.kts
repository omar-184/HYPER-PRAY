plugins {
    id("com.android.application")
}

val hpVersion = (project.findProperty("hpVersion") as String?) ?: "0.1.0"
val hpAbi = (project.findProperty("hpAbi") as String?) ?: "arm64-v8a"
val hpCode = hpVersion.split(".").map { it.toIntOrNull() ?: 0 }
    .let { (it.getOrElse(0) { 0 } * 10000) + (it.getOrElse(1) { 0 } * 100) + it.getOrElse(2) { 0 } }

android {
    namespace = "app.hyperpray"
    compileSdk = 36
    buildToolsVersion = "36.0.0"

    defaultConfig {
        applicationId = "app.hyperpray"
        minSdk = 29
        targetSdk = 36
        versionCode = hpCode
        versionName = hpVersion
        ndk {
            abiFilters += hpAbi
        }
    }

    // The app's own key, when the build has it. Android takes an update only
    // when it is signed like the app it replaces.
    val hpKey = System.getenv("HP_KEYSTORE")
    signingConfigs {
        if (!hpKey.isNullOrEmpty()) {
            create("own") {
                storeFile = file(hpKey)
                storePassword = System.getenv("HP_KEYSTORE_PASSWORD")
                keyAlias = "hyper-pray"
                keyPassword = System.getenv("HP_KEYSTORE_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Otherwise test-signed: it installs, but cannot update the app.
            signingConfig = signingConfigs.findByName("own") ?: signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
