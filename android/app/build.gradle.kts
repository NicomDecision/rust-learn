plugins {
  id("com.android.application")
}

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
      abiFilters += listOf("arm64-v8a")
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
