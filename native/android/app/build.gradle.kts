plugins {
    id("com.android.application")
    kotlin("plugin.compose")
}

val appVersion = (findProperty("appVersion") as String?) ?: "0.1.0"
val parts = appVersion.split(".").map { it.toIntOrNull() ?: 0 }

android {
    namespace = "app.turbopantry"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        // Its final id (owner, 2026-12-26). The released web app has another one (nz.turbo.turbopantry), so both can be installed until the owner says it takes over.
        applicationId = "turbonzl.turbopantry.android"
        minSdk = 29
        targetSdk = 36
        versionCode = maxOf(parts.getOrElse(0) { 0 } * 1000000 + parts.getOrElse(1) { 0 } * 10000 + minOf(parts.getOrElse(2) { 0 }, 9999), 1)
        versionName = appVersion
        ndk { abiFilters += ((findProperty("abi") as String?) ?: "arm64-v8a,x86_64").split(",") }
    }
    // The TurboSuite key (turboengine signing/README.md): the CI job decrypts it. Android only installs an update signed with the same key, so never replace it.
    // Without it (a build somewhere else) the public debug key is used, which cannot be installed over a real one.
    val suite: String? = System.getenv("ANDROID_KEYSTORE_PATH")
    signingConfigs {
        if (suite != null) create("suite") { storeFile = file(suite); storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD"); keyAlias = System.getenv("ANDROID_KEY_ALIAS"); keyPassword = System.getenv("ANDROID_KEY_PASSWORD") }
    }
    buildTypes {
        release {
            signingConfig = signingConfigs.getByName(if (suite != null) "suite" else "debug")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "keep.pro")
        }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    sourceSets.getByName("main") { jniLibs.srcDirs(rootProject.file("../target/jniLibs")) }
}

dependencies {
    implementation(project(":kit")) // the TurboSuite's look; it brings Compose and Backdrop
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    // pictures: memory and disk cache, sized to where they are drawn
    implementation("io.coil-kt.coil3:coil-compose:3.6.3")
    implementation("io.coil-kt.coil3:coil-network-okhttp:3.6.3")
    // reading and drawing pairing codes
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
}
