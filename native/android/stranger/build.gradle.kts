// Only for the emulator run (ci/drive.mjs): an app that is not TurboSuite and asks TurboPantry's voice service all the same. It is never published.
plugins { id("com.android.application") }
android {
    namespace = "stranger"
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    defaultConfig { applicationId = "turbonzl.turbopantry.stranger"; minSdk = 29; targetSdk = 36; versionCode = 1; versionName = "1" }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}
