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
    versionCode = providers.environmentVariable("ANDROID_VERSION_CODE").orNull?.toIntOrNull() ?: 1
    versionName = providers.environmentVariable("APP_VERSION").orNull?.takeIf { it.isNotBlank() } ?: "0.0.0"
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

  packaging {
    jniLibs {
      excludes += "**/libgpui_mobile.so"
    }
  }

  dependencies {
    testImplementation("junit:junit:4.13.2")
  }
}
