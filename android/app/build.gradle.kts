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

    buildTypes {
        release {
            isMinifyEnabled = false
            // Test-signed until the app has its own key: it installs by
            // hand, but a later version signed otherwise cannot replace it.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
