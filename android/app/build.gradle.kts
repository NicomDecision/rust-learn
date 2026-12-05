plugins {
  id("com.android.application")
}

// ABIs to package. Defaults to the release ABI; pass -Pabi=x86_64 to build an
// emulator/Waydroid APK instead.
val abis = (providers.gradleProperty("abi").orNull?.takeIf { it.isNotBlank() } ?: "arm64-v8a")
  .split(',')
  .map { it.trim() }
  .filter { it.isNotEmpty() }

android {
  namespace = "com.nicomua.guessgame"
  compileSdk = 35

  defaultConfig {
    applicationId = "com.nicomua.guessgame"
    minSdk = 26
    targetSdk = 35
    versionCode = 1
    versionName = providers.environmentVariable("APP_VERSION").getOrElse("0.1.8")
    ndk {
      abiFilters += abis
    }
    manifestPlaceholders["nativeLibraryName"] = "guess_game"
  }

  buildTypes {
    getByName("release") {
      signingConfig = signingConfigs.getByName("debug")
    }
  }

  dependencies {
    testImplementation("junit:junit:4.13.2")
  }
}
