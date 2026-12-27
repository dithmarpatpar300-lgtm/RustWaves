plugins {
    id("com.android.application")
}

android {
    namespace = "pe.rustwaves"
    compileSdk = 37

    defaultConfig {
        applicationId = "pe.rustwaves"
        minSdk = 29
        targetSdk = 37
        versionCode = 14
        versionName = "0.6.4"
        ndk { abiFilters += "arm64-v8a" }
    }
}

dependencies {
    // Lector de QR de Google: no pide permiso de cámara.
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
}
